//! Covers: the picture a user chooses for a game, shown large when the mouse rests on its row.
//!
//! Nothing is bundled and nothing is fetched here: the user picks a PNG or JPEG file on their own PC,
//! it is shrunk to `COVER_SIDE` pixels, saved as a small JPEG in a `covers` folder next to
//! `projects.json`, and read back from there. No Windows code: it is all unit-tested.

use super::*;

/// The longest side of a stored cover, in pixels.
pub const COVER_SIDE: usize = 256;
/// Largest file accepted when the user picks a picture: a scan of a box can be a few megabytes.
pub const MAX_COVER_SOURCE_BYTES: usize = 12_000_000;
/// Largest stored cover that is read back (a cover written by this app is far smaller).
const MAX_COVER_FILE_BYTES: usize = 400_000;
const COVER_QUALITY: u8 = 85;

/// Name of the cover file of a project: a hash of its key, so any odd character is harmless.
pub fn cover_name(key: &str) -> String {
    cache_name(key).replace(".kzt", ".jpg")
}

/// A picture the user chose, made ready to keep: read, flattened on white (a cover is opaque),
/// shrunk to `COVER_SIDE` and written as a JPEG.
pub fn prepare_cover(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let src = decode_image_max(bytes, MAX_COVER_SOURCE_BYTES)?;
    let small = shrink_to(&src, COVER_SIDE);
    let mut rgb = Vec::with_capacity(small.w * small.h * 3);
    for v in &small.px {
        let (a, r, g, b) = ((v >> 24) & 0xFF, (v >> 16) & 0xFF, (v >> 8) & 0xFF, v & 0xFF);
        // premultiplied colour over white: c + (255 - a)
        for c in [r, g, b] {
            rgb.push((c + (255 - a)).min(255) as u8);
        }
    }
    let mut out = Vec::new();
    let enc = jpeg_encoder::Encoder::new(&mut out, COVER_QUALITY);
    enc.encode(&rgb, small.w as u16, small.h as u16, jpeg_encoder::ColorType::Rgb).map_err(|e| e.to_string())?;
    Ok(out)
}

/// The picture scaled, proportions kept, so that its longest side is `side` (enlarged if it is smaller).
pub fn fit_inside(src: &Pixmap, side: usize) -> Pixmap {
    let longest = src.w.max(src.h).max(1);
    let s = side.max(1) as f32 / longest as f32;
    resample(src, ((src.w as f32 * s).round() as usize).max(1), ((src.h as f32 * s).round() as usize).max(1))
}

/// "Ridge Racer Type 4" -> "RRT": the first letters of the first three words (a card without a cover).
pub fn initials(name: &str) -> String {
    let s: String = name.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).take(3).filter_map(|w| w.chars().next()).flat_map(|c| c.to_uppercase()).collect();
    if s.is_empty() { "?".into() } else { s }
}

/// A stored cover read back; `None` for anything that is not a JPEG or PNG of the expected size.
pub fn read_cover(bytes: &[u8]) -> Option<Pixmap> {
    let pm = decode_image_max(bytes, MAX_COVER_FILE_BYTES).ok()?;
    (pm.w <= COVER_SIDE && pm.h <= COVER_SIDE).then_some(pm)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A PNG of `w` x `h` made of two colours, with the alpha asked for.
    fn png(w: u32, h: u32, alpha: u8) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, w, h);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut wr = enc.write_header().unwrap();
            let mut data = Vec::new();
            for y in 0..h {
                for x in 0..w {
                    let left = x < w / 2;
                    data.extend_from_slice(&[if left { 200 } else { 10 }, 40, if left { 20 } else { 220 }, alpha]);
                    let _ = y;
                }
            }
            wr.write_image_data(&data).unwrap();
        }
        out
    }

    #[test]
    fn a_big_picture_becomes_a_small_jpeg() {
        let jpg = prepare_cover(&png(1000, 800, 255)).unwrap();
        assert!(jpg.starts_with(&[0xFF, 0xD8]));
        assert!(jpg.len() < 40_000, "{} bytes", jpg.len());
        let pm = read_cover(&jpg).unwrap();
        assert_eq!((pm.w, pm.h), (256, 205)); // proportions kept, longest side 256
        // left half red-ish, right half blue-ish (a JPEG is close, not exact)
        let (l, r) = (pm.px[100 * pm.w + 30], pm.px[100 * pm.w + 220]);
        assert!(((l >> 16) & 0xFF) > 150 && (r & 0xFF) > 150);
    }

    #[test]
    fn a_small_picture_is_not_enlarged() {
        let pm = read_cover(&prepare_cover(&png(100, 150, 255)).unwrap()).unwrap();
        assert_eq!((pm.w, pm.h), (100, 150));
    }

    #[test]
    fn a_transparent_picture_goes_on_white() {
        let pm = read_cover(&prepare_cover(&png(64, 64, 0)).unwrap()).unwrap();
        let v = pm.px[32 * 64 + 32];
        assert!(((v >> 16) & 0xFF) > 240 && ((v >> 8) & 0xFF) > 240 && (v & 0xFF) > 240);
    }

    #[test]
    fn what_is_not_a_picture_is_refused() {
        assert!(prepare_cover(b"hello").is_err());
        assert!(prepare_cover(&[]).is_err());
        assert!(read_cover(b"GIF89a....").is_none());
        let big = vec![0xFFu8; MAX_COVER_SOURCE_BYTES + 1];
        assert!(prepare_cover(&big).is_err());
    }

    #[test]
    fn fitting_keeps_the_proportions() {
        let pm = read_cover(&prepare_cover(&png(200, 100, 255)).unwrap()).unwrap();
        let big = fit_inside(&pm, 400);
        assert_eq!((big.w, big.h), (400, 200));
        let small = fit_inside(&pm, 50);
        assert_eq!((small.w, small.h), (50, 25));
    }

    #[test]
    fn initials_are_the_first_letters() {
        assert_eq!(initials("Ridge Racer Type 4"), "RRT");
        assert_eq!(initials("rally de africa"), "RDA");
        assert_eq!(initials("Zelda"), "Z");
        assert_eq!(initials("  "), "?");
        assert_eq!(initials("Gran-Turismo 7 (PS4)"), "GT7");
    }

    #[test]
    fn a_cover_file_has_its_own_name() {
        assert_eq!(cover_name("github.com/a/b"), cover_name("GitHub.com/a/B"));
        assert!(cover_name("x").ends_with(".jpg"));
        assert_ne!(cover_name("x"), cover_name("y"));
    }
}
