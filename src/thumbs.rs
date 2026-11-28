//! Small pictures next to the projects: where to get one, how to read it, how to keep it.
//!
//! The picture of a project is the avatar of its owner (GitHub) or the avatar the server states for the
//! project or its owner (GitLab, Gitea, Forgejo, Codeberg). Nothing is bundled: every picture is
//! downloaded by the user's own copy of the app, only when the user turns the option on, and kept in a
//! small cache folder next to `projects.json`.
//!
//! Whatever comes from the network is untrusted: the picture's address must stay on the project's own
//! site, its size is capped before reading, a picture that cannot be read is dropped, and the cache
//! file is checked before use. No Windows code here: it is all unit-tested.

use super::*;

/// The longest side of a stored picture, in pixels.
pub const STORE_SIDE: usize = 64;
/// Largest download accepted for one picture.
pub const MAX_IMAGE_BYTES: usize = 1_500_000;
/// Largest picture (width x height) that is decoded.
const MAX_PIXELS: u64 = 16_000_000;

const CACHE_MAGIC: &[u8; 4] = b"KZT1";

/// Name of the cache file of a project: a hash of its key, so any odd character is harmless.
pub fn cache_name(key: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in key.to_lowercase().bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{:016x}.kzt", h)
}

/// Whether `url` may be fetched as the picture of `p`: https (or the very scheme the project was
/// added with), on the project's own site, and plain.
pub fn image_url_ok(p: &Project, url: &str) -> bool {
    let base = project_base(p);
    let prefix = format!("{}/", base.to_lowercase());
    url.len() <= 400
        && url.to_lowercase().starts_with(&prefix)
        && !url[prefix.len()..].starts_with('/')
        && url.chars().all(|c| c.is_ascii_graphic())
        && !url[prefix.len() - 1..].contains('@')
}

/// Where the picture of `p` is: for GitHub a fixed address built here, for the other sites the one the
/// server states in the project's data (project avatar first, then the owner's).
pub fn image_url(net: &dyn Net, p: &Project) -> Option<String> {
    let kind = match p.kind.as_deref() {
        None if host_of(p).is_none() => {
            return Some(format!("https://github.com/{}.png?size=128", url_quote(&p.owner)));
        }
        Some(k @ ("gitlab" | "gitea")) => k,
        _ => return None,
    };
    let path = vec![p.owner.clone(), p.repo.clone()];
    let d = net.http_json(&api_url(&project_base(p), kind, &path, "")).ok()?;
    let want = |v: Option<&Value>| v.and_then(|x| x.as_str()).filter(|s| !s.is_empty()).map(String::from);
    let owner_key = if kind == "gitea" { "owner" } else { "namespace" };
    let mut found = [want(d.get("avatar_url")), want(d.get(owner_key).and_then(|o| o.get("avatar_url")))];
    // a server may state a path instead of a full address
    for f in found.iter_mut().flatten() {
        if f.starts_with('/') && !f.starts_with("//") {
            *f = format!("{}{}", project_base(p), f);
        }
    }
    found.into_iter().flatten().find(|u| image_url_ok(p, u))
}

/// Read a PNG or JPEG into premultiplied pixels. Anything else, or anything too large, is an error.
pub fn decode_image(bytes: &[u8]) -> Result<Pixmap, String> {
    decode_image_max(bytes, MAX_IMAGE_BYTES)
}

/// Like `decode_image`, with the largest accepted file size given.
pub fn decode_image_max(bytes: &[u8], max_bytes: usize) -> Result<Pixmap, String> {
    if bytes.len() > max_bytes {
        return Err("picture too large".into());
    }
    let (w, h, rgba) = if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        decode_png(bytes)?
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        decode_jpeg(bytes)?
    } else {
        return Err("not a PNG or JPEG picture".into());
    };
    if w == 0 || h == 0 || rgba.len() != w * h * 4 {
        return Err("empty picture".into());
    }
    let px = rgba
        .chunks_exact(4)
        .map(|c| {
            let a = c[3] as u32;
            let m = |v: u8| (v as u32 * a + 127) / 255;
            (a << 24) | (m(c[0]) << 16) | (m(c[1]) << 8) | m(c[2])
        })
        .collect();
    Ok(Pixmap { w, h, px })
}

fn decode_png(bytes: &[u8]) -> Result<(usize, usize, Vec<u8>), String> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = dec.read_info().map_err(|e| e.to_string())?;
    let (w, h) = (reader.info().width as u64, reader.info().height as u64);
    if w * h > MAX_PIXELS {
        return Err("picture too large".into());
    }
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let frame = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let data = &buf[..frame.buffer_size()];
    let n = (frame.width * frame.height) as usize;
    let mut out = Vec::with_capacity(n * 4);
    match frame.color_type {
        png::ColorType::Rgba => out.extend_from_slice(data),
        png::ColorType::Rgb => data.chunks_exact(3).for_each(|c| out.extend_from_slice(&[c[0], c[1], c[2], 255])),
        png::ColorType::GrayscaleAlpha => data.chunks_exact(2).for_each(|c| out.extend_from_slice(&[c[0], c[0], c[0], c[1]])),
        png::ColorType::Grayscale => data.iter().for_each(|&g| out.extend_from_slice(&[g, g, g, 255])),
        png::ColorType::Indexed => return Err("indexed picture not expanded".into()),
    }
    Ok((frame.width as usize, frame.height as usize, out))
}

fn decode_jpeg(bytes: &[u8]) -> Result<(usize, usize, Vec<u8>), String> {
    let mut dec = jpeg_decoder::Decoder::new(std::io::Cursor::new(bytes));
    dec.read_info().map_err(|e| e.to_string())?;
    let info = dec.info().ok_or("no picture information")?;
    if info.width as u64 * info.height as u64 > MAX_PIXELS {
        return Err("picture too large".into());
    }
    let data = dec.decode().map_err(|e| e.to_string())?;
    let (w, h) = (info.width as usize, info.height as usize);
    let mut out = Vec::with_capacity(w * h * 4);
    match info.pixel_format {
        jpeg_decoder::PixelFormat::RGB24 => data.chunks_exact(3).for_each(|c| out.extend_from_slice(&[c[0], c[1], c[2], 255])),
        jpeg_decoder::PixelFormat::L8 => data.iter().for_each(|&g| out.extend_from_slice(&[g, g, g, 255])),
        jpeg_decoder::PixelFormat::CMYK32 => data.chunks_exact(4).for_each(|c| {
            // Adobe CMYK is stored inverted: 255 means no ink
            let k = c[3] as u32;
            let m = |v: u8| ((v as u32 * k) / 255) as u8;
            out.extend_from_slice(&[m(c[0]), m(c[1]), m(c[2]), 255]);
        }),
        jpeg_decoder::PixelFormat::L16 => return Err("16-bit grey JPEG not supported".into()),
    }
    Ok((w, h, out))
}

/// Scale `src` (premultiplied) to `w` x `h` pixels by averaging the area each new pixel covers.
pub(crate) fn resample(src: &Pixmap, w: usize, h: usize) -> Pixmap {
    let (sw, sh) = (src.w as f32, src.h as f32);
    let mut px = Vec::with_capacity(w * h);
    for y in 0..h {
        let (y0, y1) = (y as f32 * sh / h as f32, (y + 1) as f32 * sh / h as f32);
        for x in 0..w {
            let (x0, x1) = (x as f32 * sw / w as f32, (x + 1) as f32 * sw / w as f32);
            let mut acc = [0.0f32; 4];
            let mut area = 0.0f32;
            let mut sy = y0.floor() as usize;
            while (sy as f32) < y1 && sy < src.h {
                let wy = ((sy as f32 + 1.0).min(y1) - (sy as f32).max(y0)).max(0.0);
                let mut sx = x0.floor() as usize;
                while (sx as f32) < x1 && sx < src.w {
                    let wx = ((sx as f32 + 1.0).min(x1) - (sx as f32).max(x0)).max(0.0);
                    let wgt = wx * wy;
                    let v = src.px[sy * src.w + sx];
                    acc[0] += ((v >> 24) & 0xFF) as f32 * wgt;
                    acc[1] += ((v >> 16) & 0xFF) as f32 * wgt;
                    acc[2] += ((v >> 8) & 0xFF) as f32 * wgt;
                    acc[3] += (v & 0xFF) as f32 * wgt;
                    area += wgt;
                    sx += 1;
                }
                sy += 1;
            }
            let k = if area > 0.0 { 1.0 / area } else { 0.0 };
            let c = |v: f32| (v * k).round().clamp(0.0, 255.0) as u32;
            px.push((c(acc[0]) << 24) | (c(acc[1]) << 16) | (c(acc[2]) << 8) | c(acc[3]));
        }
    }
    Pixmap { w, h, px }
}

/// The picture as it is kept: its longest side at most `STORE_SIDE`, proportions unchanged, never enlarged.
pub fn shrink_for_store(src: &Pixmap) -> Pixmap {
    shrink_to(src, STORE_SIDE)
}

/// The picture with its longest side at most `side`, proportions unchanged, never enlarged.
pub fn shrink_to(src: &Pixmap, side: usize) -> Pixmap {
    let longest = src.w.max(src.h);
    if longest <= side {
        return src.clone();
    }
    let s = side as f32 / longest as f32;
    resample(src, ((src.w as f32 * s).round() as usize).max(1), ((src.h as f32 * s).round() as usize).max(1))
}

/// A square `side` x `side` slot with the picture inside it, whole, centred, corners rounded: what the
/// list shows. A tall cover leaves clear space left and right; nothing is cropped.
pub fn fit_square(src: &Pixmap, side: usize) -> Pixmap {
    let side = side.max(2);
    let mut out = Pixmap { w: side, h: side, px: vec![0; side * side] };
    if src.w == 0 || src.h == 0 {
        return out;
    }
    let s = side as f32 / src.w.max(src.h) as f32;
    let (dw, dh) = (((src.w as f32 * s).round() as usize).clamp(1, side), ((src.h as f32 * s).round() as usize).clamp(1, side));
    let scaled = resample(src, dw, dh);
    let (ox, oy) = ((side - dw) / 2, (side - dh) / 2);
    let radius = (dw.min(dh) as f32 * 0.16).max(1.0);
    for y in 0..dh {
        for x in 0..dw {
            let cover = coverage_of_round_box(x as f32 + 0.5, y as f32 + 0.5, dw as f32, dh as f32, radius);
            let v = scaled.px[y * dw + x];
            let m = |sh: u32| (((v >> sh) & 0xFF) as f32 * cover).round() as u32;
            out.px[(y + oy) * side + x + ox] = (m(24) << 24) | (m(16) << 16) | (m(8) << 8) | m(0);
        }
    }
    out
}

/// A picture ready to keep on disk: "KZT1", width, height (16 bits each), then the pixels.
pub fn to_cache(p: &Pixmap) -> Vec<u8> {
    let mut v = Vec::with_capacity(8 + p.px.len() * 4);
    v.extend_from_slice(CACHE_MAGIC);
    v.extend_from_slice(&(p.w as u16).to_le_bytes());
    v.extend_from_slice(&(p.h as u16).to_le_bytes());
    for px in &p.px {
        v.extend_from_slice(&px.to_le_bytes());
    }
    v
}

/// Read a cache file back; `None` for anything that is not exactly what `to_cache` writes.
pub fn from_cache(bytes: &[u8]) -> Option<Pixmap> {
    if bytes.len() < 8 || &bytes[..4] != CACHE_MAGIC {
        return None;
    }
    let (w, h) = (u16::from_le_bytes([bytes[4], bytes[5]]) as usize, u16::from_le_bytes([bytes[6], bytes[7]]) as usize);
    if w == 0 || h == 0 || w > STORE_SIDE || h > STORE_SIDE || bytes.len() != 8 + w * h * 4 {
        return None;
    }
    let px = bytes[8..].chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
    Some(Pixmap { w, h, px })
}

/// Fetch, read and shrink the picture of one project.
pub fn fetch_thumb(net: &dyn Net, p: &Project) -> Result<Pixmap, GitHubError> {
    let url = image_url(net, p).ok_or_else(|| GitHubError::NotFound(t("No picture found for this project.").into()))?;
    let bytes = net.http_bytes(&url, MAX_IMAGE_BYTES)?;
    let pm = decode_image(&bytes).map_err(|_| GitHubError::Other(t("The picture could not be read.").into()))?;
    Ok(shrink_for_store(&pm))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::MockNet;

    fn project(host: Option<&str>, kind: Option<&str>, owner: &str, repo: &str) -> Project {
        Project {
            owner: owner.into(),
            repo: repo.into(),
            host: host.map(String::from),
            kind: kind.map(String::from),
            title: repo.into(),
            description: String::new(),
            html_url: String::new(),
            include_prereleases: true,
            fmt: Some(2),
            latest: None,
            seen_id: None,
            seen_tag: None,
            last_checked: String::new(),
            error: None,
            custom_name: None,
            category: None,
        }
    }

    fn solid(w: usize, h: usize, argb: u32) -> Pixmap {
        Pixmap { w, h, px: vec![argb; w * h] }
    }

    fn png_bytes(w: u32, h: u32, color: png::ColorType, data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(color);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().unwrap().write_image_data(data).unwrap();
        out
    }

    // a 2 x 2 JPEG (red, green / blue, white), made with an image tool
    const JPEG_2X2: &[u8] = &[
        0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, 0x4A, 0x46, 0x49, 0x46, 0x00, 0x01, 0x01, 0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0xFF, 0xDB, 0x00, 0x43, 0x00, 0x03, 0x02, 0x02, 0x03, 0x02, 0x02, 0x03,
        0x03, 0x03, 0x03, 0x04, 0x03, 0x03, 0x04, 0x05, 0x08, 0x05, 0x05, 0x04, 0x04, 0x05, 0x0A, 0x07, 0x07, 0x06, 0x08, 0x0C, 0x0A, 0x0C, 0x0C, 0x0B, 0x0A, 0x0B, 0x0B, 0x0D, 0x0E, 0x12, 0x10, 0x0D,
        0x0E, 0x11, 0x0E, 0x0B, 0x0B, 0x10, 0x16, 0x10, 0x11, 0x13, 0x14, 0x15, 0x15, 0x15, 0x0C, 0x0F, 0x17, 0x18, 0x16, 0x14, 0x18, 0x12, 0x14, 0x15, 0x14, 0xFF, 0xDB, 0x00, 0x43, 0x01, 0x03, 0x04,
        0x04, 0x05, 0x04, 0x05, 0x09, 0x05, 0x05, 0x09, 0x14, 0x0D, 0x0B, 0x0D, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14,
        0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0xFF, 0xC0,
        0x00, 0x11, 0x08, 0x00, 0x02, 0x00, 0x02, 0x03, 0x01, 0x11, 0x00, 0x02, 0x11, 0x01, 0x03, 0x11, 0x01, 0xFF, 0xC4, 0x00, 0x1F, 0x00, 0x00, 0x01, 0x05, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0xFF, 0xC4, 0x00, 0xB5, 0x10, 0x00, 0x02, 0x01, 0x03, 0x03, 0x02, 0x04, 0x03, 0x05,
        0x05, 0x04, 0x04, 0x00, 0x00, 0x01, 0x7D, 0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21, 0x31, 0x41, 0x06, 0x13, 0x51, 0x61, 0x07, 0x22, 0x71, 0x14, 0x32, 0x81, 0x91, 0xA1, 0x08, 0x23,
        0x42, 0xB1, 0xC1, 0x15, 0x52, 0xD1, 0xF0, 0x24, 0x33, 0x62, 0x72, 0x82, 0x09, 0x0A, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3A,
        0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4A, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5A, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6A, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7A,
        0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8A, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9A, 0xA2, 0xA3, 0xA4, 0xA5, 0xA6, 0xA7, 0xA8, 0xA9, 0xAA, 0xB2, 0xB3, 0xB4, 0xB5, 0xB6, 0xB7,
        0xB8, 0xB9, 0xBA, 0xC2, 0xC3, 0xC4, 0xC5, 0xC6, 0xC7, 0xC8, 0xC9, 0xCA, 0xD2, 0xD3, 0xD4, 0xD5, 0xD6, 0xD7, 0xD8, 0xD9, 0xDA, 0xE1, 0xE2, 0xE3, 0xE4, 0xE5, 0xE6, 0xE7, 0xE8, 0xE9, 0xEA, 0xF1,
        0xF2, 0xF3, 0xF4, 0xF5, 0xF6, 0xF7, 0xF8, 0xF9, 0xFA, 0xFF, 0xC4, 0x00, 0x1F, 0x01, 0x00, 0x03, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01,
        0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0xFF, 0xC4, 0x00, 0xB5, 0x11, 0x00, 0x02, 0x01, 0x02, 0x04, 0x04, 0x03, 0x04, 0x07, 0x05, 0x04, 0x04, 0x00, 0x01, 0x02, 0x77, 0x00,
        0x01, 0x02, 0x03, 0x11, 0x04, 0x05, 0x21, 0x31, 0x06, 0x12, 0x41, 0x51, 0x07, 0x61, 0x71, 0x13, 0x22, 0x32, 0x81, 0x08, 0x14, 0x42, 0x91, 0xA1, 0xB1, 0xC1, 0x09, 0x23, 0x33, 0x52, 0xF0, 0x15,
        0x62, 0x72, 0xD1, 0x0A, 0x16, 0x24, 0x34, 0xE1, 0x25, 0xF1, 0x17, 0x18, 0x19, 0x1A, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3A, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49,
        0x4A, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5A, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6A, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7A, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88,
        0x89, 0x8A, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9A, 0xA2, 0xA3, 0xA4, 0xA5, 0xA6, 0xA7, 0xA8, 0xA9, 0xAA, 0xB2, 0xB3, 0xB4, 0xB5, 0xB6, 0xB7, 0xB8, 0xB9, 0xBA, 0xC2, 0xC3, 0xC4,
        0xC5, 0xC6, 0xC7, 0xC8, 0xC9, 0xCA, 0xD2, 0xD3, 0xD4, 0xD5, 0xD6, 0xD7, 0xD8, 0xD9, 0xDA, 0xE2, 0xE3, 0xE4, 0xE5, 0xE6, 0xE7, 0xE8, 0xE9, 0xEA, 0xF2, 0xF3, 0xF4, 0xF5, 0xF6, 0xF7, 0xF8, 0xF9,
        0xFA, 0xFF, 0xDA, 0x00, 0x0C, 0x03, 0x01, 0x00, 0x02, 0x11, 0x03, 0x11, 0x00, 0x3F, 0x00, 0xFB, 0xAF, 0xF6, 0x6F, 0xF0, 0x1F, 0x86, 0xB5, 0x2F, 0xD9, 0xE3, 0xE1, 0x75, 0xDD, 0xDF, 0x87, 0x74,
        0x9B, 0xAB, 0xBB, 0x8F, 0x0B, 0x69, 0x72, 0xCD, 0x3C, 0xF6, 0x31, 0x3C, 0x92, 0x3B, 0x5A, 0x44, 0x59, 0x99, 0x8A, 0xE4, 0x92, 0x49, 0x24, 0x9E, 0xB9, 0xAE, 0xBE, 0x28, 0xE1, 0xEC, 0x9A, 0x96,
        0x7D, 0x8F, 0xA7, 0x4F, 0x07, 0x49, 0x45, 0x56, 0xAA, 0x92, 0x54, 0xE0, 0x92, 0x4A, 0x72, 0xB2, 0x4A, 0xDB, 0x1F, 0x3F, 0x53, 0x25, 0xCA, 0xF1, 0xF3, 0x78, 0xCC, 0x66, 0x16, 0x9D, 0x4A, 0xB5,
        0x1F, 0x34, 0xA5, 0x28, 0x46, 0x52, 0x94, 0xA5, 0xAC, 0xA5, 0x29, 0x34, 0xDB, 0x93, 0x6D, 0xB6, 0xDB, 0x6D, 0xB7, 0x76, 0x7F, 0xFF, 0xD9,
    ];

    #[test]
    fn cache_names_are_stable_and_plain() {
        assert_eq!(cache_name("Owner/Repo"), cache_name("owner/repo"));
        assert_ne!(cache_name("a/b"), cache_name("a/c"));
        let n = cache_name("../../evil/\\x");
        assert!(n.len() == 20 && n.ends_with(".kzt") && n[..16].chars().all(|c| c.is_ascii_hexdigit()), "{}", n);
    }

    #[test]
    fn png_is_read_with_its_transparency() {
        let rgba = png_bytes(2, 1, png::ColorType::Rgba, &[255, 0, 0, 255, 0, 255, 0, 128]);
        let pm = decode_image(&rgba).unwrap();
        assert_eq!((pm.w, pm.h), (2, 1));
        assert_eq!(pm.px[0], 0xFFFF0000);
        // half-transparent green, premultiplied
        assert_eq!(pm.px[1], 0x80_00_80_00);
        let rgb = png_bytes(1, 1, png::ColorType::Rgb, &[10, 20, 30]);
        assert_eq!(decode_image(&rgb).unwrap().px[0], 0xFF_0A_14_1E);
        let grey = png_bytes(1, 1, png::ColorType::Grayscale, &[100]);
        assert_eq!(decode_image(&grey).unwrap().px[0], 0xFF_64_64_64);
    }

    #[test]
    fn jpeg_is_read() {
        let pm = decode_image(JPEG_2X2).unwrap();
        assert_eq!((pm.w, pm.h), (2, 2));
        assert!(pm.px.iter().all(|p| p >> 24 == 0xFF));
    }

    #[test]
    fn junk_and_huge_pictures_are_refused() {
        assert!(decode_image(b"").is_err());
        assert!(decode_image(b"GIF89a....").is_err());
        assert!(decode_image(b"<html>not a picture</html>").is_err());
        assert!(decode_image(&[0x89, b'P', b'N', b'G', 1, 2, 3]).is_err());
        assert!(decode_image(&[0xFF, 0xD8, 0xFF, 0x00, 0x01]).is_err());
        assert!(decode_image(&vec![0u8; MAX_IMAGE_BYTES + 1]).is_err());
        // a PNG that claims 100000 x 100000 pixels is refused before any memory is spent on it
        let mut big = png_bytes(1, 1, png::ColorType::Rgb, &[1, 2, 3]);
        big[16..20].copy_from_slice(&100_000u32.to_be_bytes());
        big[20..24].copy_from_slice(&100_000u32.to_be_bytes());
        assert!(decode_image(&big).is_err());
    }

    #[test]
    fn shrinking_keeps_the_proportions_and_never_enlarges() {
        let tall = solid(200, 400, 0xFF_10_20_30);
        let s = shrink_for_store(&tall);
        assert_eq!((s.w, s.h), (32, 64));
        assert!(s.px.iter().all(|&p| p == 0xFF_10_20_30), "a flat picture stays flat");
        let small = solid(10, 20, 0xFF_00_00_00);
        assert_eq!((shrink_for_store(&small).w, shrink_for_store(&small).h), (10, 20));
    }

    #[test]
    fn averaging_blends_neighbours() {
        // black and white side by side, squeezed to one pixel: grey
        let two = Pixmap { w: 2, h: 1, px: vec![0xFF_00_00_00, 0xFF_FF_FF_FF] };
        let one = resample(&two, 1, 1);
        let c = one.px[0];
        assert_eq!(c >> 24, 0xFF);
        assert!(((c >> 16) & 0xFF).abs_diff(128) <= 1);
    }

    #[test]
    fn square_slot_centres_the_picture_and_rounds_it() {
        let cover = solid(30, 60, 0xFF_FF_00_00);
        let sq = fit_square(&cover, 40);
        assert_eq!((sq.w, sq.h), (40, 40));
        // clear space left and right of a tall picture, the picture in the middle
        assert_eq!(sq.px[20 * 40 + 2], 0);
        assert_eq!(sq.px[20 * 40 + 20], 0xFF_FF_00_00);
        // the corner of the picture itself is rounded off (the picture spans x 10..30, y 0..40)
        assert!(sq.px[10] >> 24 < 0xFF, "top-left corner of the picture is cut");
        let wide = fit_square(&solid(60, 30, 0xFF_00_FF_00), 40);
        assert_eq!(wide.px[2], 0);
        assert_eq!(wide.px[20 * 40 + 20], 0xFF_00_FF_00);
        assert_eq!(fit_square(&Pixmap { w: 0, h: 0, px: vec![] }, 10).px.len(), 100);
    }

    #[test]
    fn the_cache_round_trips_and_rejects_damage() {
        let pm = Pixmap { w: 3, h: 2, px: vec![1, 2, 3, 4, 0xFFFFFFFF, 6] };
        let bytes = to_cache(&pm);
        let back = from_cache(&bytes).unwrap();
        assert_eq!((back.w, back.h, back.px.clone()), (3, 2, pm.px.clone()));
        assert!(from_cache(&bytes[..bytes.len() - 1]).is_none());
        let mut wrong = bytes.clone();
        wrong[0] = b'X';
        assert!(from_cache(&wrong).is_none());
        let mut huge = bytes.clone();
        huge[4..6].copy_from_slice(&60000u16.to_le_bytes());
        assert!(from_cache(&huge).is_none());
        assert!(from_cache(b"").is_none());
        let mut zero = bytes;
        zero[4..6].copy_from_slice(&0u16.to_le_bytes());
        assert!(from_cache(&zero).is_none());
    }

    #[test]
    fn github_pictures_come_from_the_owner_without_asking_the_network() {
        let net = MockNet::new(Ok(String::new()));
        let p = project(None, None, "Some-Owner", "repo");
        assert_eq!(image_url(&net, &p).as_deref(), Some("https://github.com/Some-Owner.png?size=128"));
        assert!(net.calls.borrow().is_empty());
    }

    #[test]
    fn other_sites_state_their_own_picture() {
        let net = MockNet::new(Ok(String::new()))
            .url("https://codeberg.org/api/v1/repos/o/r", Ok(json!({"avatar_url": "", "owner": {"avatar_url": "https://codeberg.org/avatars/abc"}})))
            .url("https://gitlab.com/api/v4/projects/grp%2Fsub%2Fr", Ok(json!({"avatar_url": "/uploads/-/system/project/avatar/1/a.png", "namespace": {"avatar_url": "https://gitlab.com/uploads/g.png"}})));
        let cb = project(Some("codeberg.org"), Some("gitea"), "o", "r");
        assert_eq!(image_url(&net, &cb).as_deref(), Some("https://codeberg.org/avatars/abc"));
        // a path is completed with the project's own site; the project's picture comes before the owner's
        let gl = project(Some("gitlab.com"), Some("gitlab"), "grp/sub", "r");
        assert_eq!(image_url(&net, &gl).as_deref(), Some("https://gitlab.com/uploads/-/system/project/avatar/1/a.png"));
        // no kind, an unknown answer: nothing
        assert_eq!(image_url(&net, &project(Some("x.org"), None, "o", "r")), None);
        assert_eq!(image_url(&net, &project(Some("nowhere.org"), Some("gitea"), "o", "r")), None);
    }

    #[test]
    fn a_picture_on_another_site_is_not_followed() {
        let net = MockNet::new(Ok(String::new())).url(
            "https://codeberg.org/api/v1/repos/o/r",
            Ok(json!({"avatar_url": "https://evil.example/a.png", "owner": {"avatar_url": "http://codeberg.org/a.png"}})),
        );
        assert_eq!(image_url(&net, &project(Some("codeberg.org"), Some("gitea"), "o", "r")), None);
        let p = project(Some("codeberg.org"), Some("gitea"), "o", "r");
        for bad in [
            "https://codeberg.org.evil.example/a.png",
            "https://codeberg.org@evil.example/a.png",
            "https://codeberg.org//evil.example/a.png",
            "https://codeberg.org/a b.png",
            "file:///c:/x.png",
            "//evil.example/a.png",
            "",
        ] {
            assert!(!image_url_ok(&p, bad), "{}", bad);
        }
        assert!(image_url_ok(&p, "https://Codeberg.org/avatars/x?size=64"));
        assert!(!image_url_ok(&p, &format!("https://codeberg.org/{}", "a".repeat(400))));
    }

    #[test]
    fn a_whole_fetch_goes_from_address_to_stored_picture() {
        let img = png_bytes(100, 50, png::ColorType::Rgb, &vec![200u8; 100 * 50 * 3]);
        let net = MockNet::new(Ok(String::new())).bytes("https://github.com/o.png?size=128", Ok(img));
        let pm = fetch_thumb(&net, &project(None, None, "o", "r")).unwrap();
        assert_eq!((pm.w, pm.h), (64, 32));
        // not a picture
        let bad = MockNet::new(Ok(String::new())).bytes("https://github.com/o.png?size=128", Ok(b"<html>".to_vec()));
        assert!(fetch_thumb(&bad, &project(None, None, "o", "r")).is_err());
        // the server failed
        let down = MockNet::new(Ok(String::new()));
        assert!(fetch_thumb(&down, &project(None, None, "o", "r")).is_err());
    }
}
