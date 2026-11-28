//! The Neon look: anti-aliased rounded boxes with a soft glow, drawn into a pixel buffer that the
//! Windows code then blends onto the window. Windows' own drawing has no smooth edges and no glow, so
//! the shapes are computed here, pixel by pixel, from the distance to the shape's edge.
//!
//! Pure maths, no Windows code: unit-tested, and `FX_DUMP=1 cargo test --lib fx_sheet` writes a
//! sample sheet to look at.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgb(pub u8, pub u8, pub u8);

/// A COLORREF (0x00BBGGRR) as a colour.
pub fn rgb_from_colorref(c: u32) -> Rgb {
    Rgb((c & 0xFF) as u8, ((c >> 8) & 0xFF) as u8, ((c >> 16) & 0xFF) as u8)
}

/// Premultiplied BGRA pixels, one `u32` each (0xAARRGGBB): what `AlphaBlend` wants.
#[derive(Clone, Debug)]
pub struct Pixmap {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u32>,
}

impl Pixmap {
    pub fn alpha_at(&self, x: usize, y: usize) -> u8 {
        (self.px[y * self.w + x] >> 24) as u8
    }
    pub fn rgba_at(&self, x: usize, y: usize) -> (u8, u8, u8, u8) {
        let v = self.px[y * self.w + x];
        ((v >> 16) as u8, (v >> 8) as u8, v as u8, (v >> 24) as u8)
    }
}

/// How to paint a box. Every part is optional.
#[derive(Clone, Copy, Debug, Default)]
pub struct Style {
    /// Fill colour and opacity (0..1).
    pub fill: Option<(Rgb, f32)>,
    /// With `fill`: the colour the fill turns into towards the right edge.
    pub fill_to: Option<Rgb>,
    /// Border colour and width in pixels.
    pub border: Option<(Rgb, f32)>,
    /// With `border`: the colour the border turns into towards the right edge.
    pub border_to: Option<Rgb>,
    /// Glow colour, radius in pixels and strength (0..1).
    pub glow: Option<(Rgb, f32, f32)>,
}

/// Signed distance from a point to a rounded rectangle: negative inside, positive outside.
fn sd_round_box(px: f32, py: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let qx = (px - cx).abs() - (hw - r);
    let qy = (py - cy).abs() - (hh - r);
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    outside + qx.max(qy).min(0.0) - r
}

/// How much of the pixel centred at `(x, y)` lies inside a `w` x `h` rounded box with corner `radius`
/// (0 outside, 1 inside, in between on the edge). For clipping pictures to rounded corners.
pub fn coverage_of_round_box(x: f32, y: f32, w: f32, h: f32, radius: f32) -> f32 {
    let r = radius.min(w / 2.0).min(h / 2.0).max(0.0);
    (0.5 - sd_round_box(x, y, w / 2.0, h / 2.0, w / 2.0, h / 2.0, r)).clamp(0.0, 1.0)
}

fn mix(a: Rgb, b: Rgb, t: f32) -> [f32; 3] {
    let f = |x: u8, y: u8| (x as f32 * (1.0 - t) + y as f32 * t) / 255.0;
    [f(a.0, b.0), f(a.1, b.1), f(a.2, b.2)]
}

/// Paint `src` (straight colour) with opacity `a` over the premultiplied pixel `acc`.
fn over(acc: &mut [f32; 4], src: [f32; 3], a: f32) {
    let a = a.clamp(0.0, 1.0);
    let k = 1.0 - a;
    acc[0] = src[0] * a + acc[0] * k;
    acc[1] = src[1] * a + acc[1] * k;
    acc[2] = src[2] * a + acc[2] * k;
    acc[3] = a + acc[3] * k;
}

fn pack(acc: [f32; 4]) -> u32 {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
    // premultiplied, so no colour channel can exceed alpha
    let a = b(acc[3]);
    (a << 24) | (b(acc[0]).min(a) << 16) | (b(acc[1]).min(a) << 8) | b(acc[2]).min(a)
}

/// A `w` x `h` buffer holding one rounded box. The box is the buffer minus `inset` pixels on every
/// side; that margin is where the glow can spread, so make it about as large as the glow radius.
pub fn render_box(w: usize, h: usize, inset: f32, radius: f32, st: &Style) -> Pixmap {
    let (x0, y0, x1, y1) = (inset, inset, w as f32 - inset, h as f32 - inset);
    let (cx, cy, hw, hh) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0, ((x1 - x0) / 2.0).max(0.5), ((y1 - y0) / 2.0).max(0.5));
    let r = radius.min(hw).min(hh).max(0.0);
    let mut px = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let d = sd_round_box(fx, fy, cx, cy, hw, hh, r);
            let t = ((fx - x0) / (x1 - x0).max(1.0)).clamp(0.0, 1.0);
            let mut acc = [0.0f32; 4];
            if let Some((c, radius, strength)) = st.glow {
                // strongest at the edge, fading with the distance; inside it only tints a see-through fill
                // and it must be gone by the edge of the buffer (`inset` away), or a square shows around the box
                let k = if d <= 0.0 { strength } else { (-d / radius.max(0.5)).exp() * strength * (1.0 - d / (inset - 0.5).max(1.0)).clamp(0.0, 1.0) };
                if k > 0.0 {
                    over(&mut acc, mix(c, c, 0.0), k);
                }
            }
            if let Some((c, opacity)) = st.fill {
                over(&mut acc, mix(c, st.fill_to.unwrap_or(c), t), (0.5 - d).clamp(0.0, 1.0) * opacity);
            }
            if let Some((c, bw)) = st.border {
                let outer = (0.5 - d).clamp(0.0, 1.0);
                let inner = (d + bw + 0.5).clamp(0.0, 1.0);
                over(&mut acc, mix(c, st.border_to.unwrap_or(c), t), outer * inner);
            }
            px.push(pack(acc));
        }
    }
    Pixmap { w, h, px }
}

/// The flags of the language menu. Drawn here, because Windows has no flag glyphs in its fonts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Flag {
    Uk,
    Italy,
    Spain,
    Brazil,
    France,
}

/// The colour of a flag at a point, `(u, v)` each from 0 to 1 across the flag.
fn flag_colour(flag: Flag, u: f32, v: f32) -> Rgb {
    match flag {
        Flag::Italy => match (u * 3.0) as u32 {
            0 => Rgb(0, 146, 70),
            1 => Rgb(255, 255, 255),
            _ => Rgb(206, 43, 55),
        },
        Flag::France => match (u * 3.0) as u32 {
            0 => Rgb(0, 85, 164),
            1 => Rgb(255, 255, 255),
            _ => Rgb(239, 65, 53),
        },
        Flag::Brazil => {
            // 20 x 14 units: green field, yellow rhombus, blue disc with a white band
            let (x, y) = (u * 20.0, v * 14.0);
            let (dx, dy) = (x - 10.0, y - 7.0);
            if (dx * dx + dy * dy).sqrt() <= 3.5 {
                let band = ((x - 10.0).powi(2) + (y - 15.0).powi(2)).sqrt();
                if (band - 8.2).abs() < 0.6 {
                    Rgb(255, 255, 255)
                } else {
                    Rgb(0, 39, 118)
                }
            } else if dx.abs() / 8.3 + dy.abs() / 5.8 <= 1.0 {
                Rgb(255, 223, 0)
            } else {
                Rgb(0, 156, 59)
            }
        }
        Flag::Spain => {
            if (0.25..0.75).contains(&v) {
                Rgb(241, 191, 0)
            } else {
                Rgb(170, 21, 27)
            }
        }
        Flag::Uk => {
            // the Union Jack on a 60 x 30 sheet: blue, white and red saltire, white and red cross
            let (x, y) = (u * 60.0, v * 30.0);
            let len = (30.0f32 * 30.0 + 60.0 * 60.0).sqrt();
            let d1 = (x * 30.0 - y * 60.0).abs() / len;
            let d2 = (x * 30.0 + y * 60.0 - 1800.0).abs() / len;
            let diag = d1.min(d2);
            let (ax, ay) = ((x - 30.0).abs(), (y - 15.0).abs());
            let cross = ax.min(ay);
            if cross < 3.0 {
                Rgb(200, 16, 46)
            } else if cross < 5.0 {
                Rgb(255, 255, 255)
            } else if diag < 1.2 {
                Rgb(200, 16, 46)
            } else if diag < 3.2 {
                Rgb(255, 255, 255)
            } else {
                Rgb(1, 33, 105)
            }
        }
    }
}

/// A flag with softly rounded corners and a faint edge, smoothed by sampling each pixel 4 x 4 times.
pub fn render_flag(flag: Flag, w: usize, h: usize, radius: f32) -> Pixmap {
    const N: usize = 4;
    let (wf, hf) = (w.max(1) as f32, h.max(1) as f32);
    let mut px = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let (mut r, mut g, mut b, mut a) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            for sy in 0..N {
                for sx in 0..N {
                    let fx = x as f32 + (sx as f32 + 0.5) / N as f32;
                    let fy = y as f32 + (sy as f32 + 0.5) / N as f32;
                    // inside the rounded rectangle?
                    let d = sd_round_box(fx, fy, wf / 2.0, hf / 2.0, wf / 2.0, hf / 2.0, radius);
                    if d > 0.0 {
                        continue;
                    }
                    let Rgb(cr, cg, cb) = flag_colour(flag, fx / wf, fy / hf);
                    let (mut cr, mut cg, mut cb) = (cr as f32, cg as f32, cb as f32);
                    // a faint dark edge, so a white stripe does not melt into a light background
                    if d > -0.9 {
                        let k = 0.78;
                        cr *= k;
                        cg *= k;
                        cb *= k;
                    }
                    r += cr;
                    g += cg;
                    b += cb;
                    a += 1.0;
                }
            }
            let n = (N * N) as f32;
            // premultiplied: the colour already carries the coverage
            let (pr, pg, pb, pa) = (r / n, g / n, b / n, a / n * 255.0);
            px.push(((pa.round() as u32) << 24) | ((pr.round() as u32) << 16) | ((pg.round() as u32) << 8) | pb.round() as u32);
        }
    }
    Pixmap { w, h, px }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CYAN: Rgb = Rgb(25, 240, 255);
    const MAGENTA: Rgb = Rgb(255, 61, 219);

    #[test]
    fn flags_have_their_colours() {
        let (w, h) = (66, 44);
        let it = render_flag(Flag::Italy, w, h, 4.0);
        assert_eq!(it.rgba_at(10, 22), (0, 146, 70, 255));
        assert_eq!(it.rgba_at(33, 22), (255, 255, 255, 255));
        assert_eq!(it.rgba_at(56, 22), (206, 43, 55, 255));
        let es = render_flag(Flag::Spain, w, h, 4.0);
        assert_eq!(es.rgba_at(33, 5), (170, 21, 27, 255));
        assert_eq!(es.rgba_at(33, 22), (241, 191, 0, 255));
        let uk = render_flag(Flag::Uk, w, h, 4.0);
        assert_eq!(uk.rgba_at(33, 22), (200, 16, 46, 255)); // red cross in the middle
        assert_eq!(uk.rgba_at(17, 4), (1, 33, 105, 255)); // blue between the arms
        let br = render_flag(Flag::Brazil, w, h, 4.0);
        assert_eq!(br.rgba_at(3, 6), (0, 156, 59, 255)); // green field
        assert_eq!(br.rgba_at(14, 22), (255, 223, 0, 255)); // yellow rhombus
        assert_eq!(br.rgba_at(33, 15), (0, 39, 118, 255)); // blue disc
        let fr = render_flag(Flag::France, w, h, 4.0);
        assert_eq!(fr.rgba_at(10, 22), (0, 85, 164, 255));
        assert_eq!(fr.rgba_at(33, 22), (255, 255, 255, 255));
        assert_eq!(fr.rgba_at(56, 22), (239, 65, 53, 255));
        // the corners are rounded: fully clear at the very corner
        for f in [&it, &es, &uk, &br, &fr] {
            assert_eq!(f.alpha_at(0, 0), 0);
            assert_eq!(f.alpha_at(w / 2, h / 2), 255);
        }
    }

    #[test]
    fn colorref_order() {
        assert_eq!(rgb_from_colorref(0x00_30_3B_FF), Rgb(0xFF, 0x3B, 0x30)); // BBGGRR -> RGB
    }

    #[test]
    fn distance_to_a_rounded_box() {
        // centre of a 100x40 box with radius 10: 20 from the nearest (top/bottom) edge
        assert!((sd_round_box(50.0, 20.0, 50.0, 20.0, 50.0, 20.0, 10.0) + 20.0).abs() < 1e-4);
        // on the middle of the left edge
        assert!(sd_round_box(0.0, 20.0, 50.0, 20.0, 50.0, 20.0, 10.0).abs() < 1e-4);
        // 5 px beyond the right edge
        assert!((sd_round_box(105.0, 20.0, 50.0, 20.0, 50.0, 20.0, 10.0) - 5.0).abs() < 1e-4);
        // a corner is rounded: the box's own corner point is outside the shape
        assert!(sd_round_box(0.0, 0.0, 50.0, 20.0, 50.0, 20.0, 10.0) > 2.0);
    }

    #[test]
    fn solid_box_is_opaque_inside_smooth_on_the_edge_and_clear_outside() {
        let st = Style { fill: Some((CYAN, 1.0)), ..Default::default() };
        let pm = render_box(60, 30, 4.5, 8.0, &st);
        assert_eq!(pm.rgba_at(30, 15), (25, 240, 255, 255));
        assert_eq!(pm.alpha_at(0, 0), 0); // outside, and no glow asked for
        assert_eq!(pm.alpha_at(30, 1), 0);
        // the edge is anti-aliased: the left edge runs through the middle of pixel 4, so it is half covered
        let edge = pm.alpha_at(4, 15);
        assert!(edge > 100 && edge < 160, "edge alpha {}", edge);
        // the rounded corner leaves the corner pixel of the box empty
        assert_eq!(pm.alpha_at(4, 4), 0);
    }

    #[test]
    fn pixels_are_premultiplied() {
        let st = Style { fill: Some((MAGENTA, 0.5)), glow: Some((CYAN, 6.0, 0.8)), border: Some((CYAN, 1.5)), ..Default::default() };
        let pm = render_box(80, 40, 8.0, 10.0, &st);
        for &v in &pm.px {
            let (a, r, g, b) = ((v >> 24) & 255, (v >> 16) & 255, (v >> 8) & 255, v & 255);
            assert!(r <= a && g <= a && b <= a, "{:08x}", v);
        }
    }

    #[test]
    fn glow_fades_with_distance_and_is_symmetric() {
        let st = Style { fill: Some((Rgb(10, 12, 30), 1.0)), glow: Some((MAGENTA, 6.0, 0.9)), ..Default::default() };
        let pm = render_box(100, 50, 14.0, 10.0, &st);
        // walking away from the left edge (x = 14) at mid height: strictly dimmer, then gone
        let a: Vec<u8> = (0..14).rev().map(|x| pm.alpha_at(x, 25)).collect();
        assert!(a.windows(2).all(|w| w[0] >= w[1]), "{:?}", a);
        assert!(a[0] > 100 && *a.last().unwrap() < 40, "{:?}", a);
        // left/right and top/bottom mirror each other
        assert_eq!(pm.alpha_at(3, 25), pm.alpha_at(96, 25));
        assert_eq!(pm.alpha_at(50, 3), pm.alpha_at(50, 46));
    }


    #[test]
    fn glow_is_gone_at_the_edge_of_the_buffer() {
        let st = Style { fill: Some((Rgb(10, 12, 30), 1.0)), glow: Some((MAGENTA, 6.0, 1.0)), ..Default::default() };
        let pm = render_box(100, 50, 10.0, 10.0, &st);
        for x in 0..pm.w {
            assert_eq!((pm.alpha_at(x, 0), pm.alpha_at(x, pm.h - 1)), (0, 0), "x={}", x);
        }
        for y in 0..pm.h {
            assert_eq!((pm.alpha_at(0, y), pm.alpha_at(pm.w - 1, y)), (0, 0), "y={}", y);
        }
        // yet it is visible just outside the box
        assert!(pm.alpha_at(8, 25) > 60);
    }

    #[test]
    fn border_and_horizontal_gradient() {
        let st = Style { border: Some((CYAN, 2.0)), border_to: Some(MAGENTA), ..Default::default() };
        let pm = render_box(200, 40, 2.0, 12.0, &st);
        assert_eq!(pm.alpha_at(100, 20), 0); // hollow
        let (lr, _, lb, la) = pm.rgba_at(2, 20); // left edge: cyan (low red)
        let (rr, _, _, ra) = pm.rgba_at(197, 20); // right edge: magenta (high red)
        assert!(la > 200 && ra > 200 && lr < 80 && rr > 200 && lb > 200, "{:?} {:?}", (lr, lb, la), (rr, ra));
    }

    #[test]
    fn a_pill_with_full_radius_is_a_circle() {
        let st = Style { fill: Some((Rgb(255, 59, 48), 1.0)), ..Default::default() };
        let pm = render_box(20, 20, 1.0, 100.0, &st); // radius is capped at half the size
        assert_eq!(pm.alpha_at(10, 10), 255);
        assert_eq!(pm.alpha_at(1, 1), 0); // a square's corner is empty
        assert_eq!(pm.alpha_at(18, 18), 0);
        assert!(pm.alpha_at(10, 1) > 0); // but the middle of the top is not
    }

    #[test]
    fn degenerate_sizes_do_not_panic() {
        let st = Style { fill: Some((CYAN, 1.0)), glow: Some((CYAN, 4.0, 1.0)), border: Some((CYAN, 1.0)), ..Default::default() };
        for (w, h, inset) in [(1, 1, 0.0), (2, 2, 5.0), (10, 3, 1.0), (0, 0, 0.0)] {
            let pm = render_box(w, h, inset, 8.0, &st);
            assert_eq!(pm.px.len(), w * h);
        }
    }

    /// `FX_DUMP=1 cargo test --lib fx_sheet` writes /tmp/fx_sheet.ppm: the shapes of the Neon look on
    /// the window colour, for a look at the real output of this code.
    #[test]
    fn fx_sheet() {
        if std::env::var_os("FX_DUMP").is_none() {
            return;
        }
        let (bw, bh) = (760usize, 300usize);
        let mut canvas = vec![[7u8, 9, 18]; bw * bh];
        let mut put = |pm: &Pixmap, ox: usize, oy: usize| {
            for y in 0..pm.h {
                for x in 0..pm.w {
                    let (r, g, b, a) = pm.rgba_at(x, y);
                    let d = &mut canvas[(oy + y) * bw + ox + x];
                    let k = 255 - a as u32;
                    *d = [(r as u32 + d[0] as u32 * k / 255).min(255) as u8, (g as u32 + d[1] as u32 * k / 255).min(255) as u8, (b as u32 + d[2] as u32 * k / 255).min(255) as u8];
                }
            }
        };
        let btn = Style { fill: Some((Rgb(18, 22, 45), 1.0)), border: Some((Rgb(47, 55, 104), 1.0)), ..Default::default() };
        let primary = Style { fill: Some((Rgb(18, 22, 45), 1.0)), border: Some((CYAN, 1.5)), glow: Some((CYAN, 5.0, 0.55)), ..Default::default() };
        let add = Style { fill: Some((MAGENTA, 1.0)), fill_to: Some(Rgb(138, 91, 255)), glow: Some((MAGENTA, 6.0, 0.6)), ..Default::default() };
        let entry = Style { fill: Some((Rgb(14, 18, 38), 1.0)), border: Some((CYAN, 1.5)), glow: Some((CYAN, 8.0, 0.5)), ..Default::default() };
        let sel = Style { fill: Some((MAGENTA, 0.18)), border: Some((MAGENTA, 1.0)), glow: Some((MAGENTA, 5.0, 0.35)), ..Default::default() };
        let pill = Style { fill: Some((MAGENTA, 0.16)), border: Some((MAGENTA, 1.2)), glow: Some((MAGENTA, 5.0, 0.5)), ..Default::default() };
        let badge = Style { fill: Some((Rgb(255, 59, 48), 1.0)), ..Default::default() };
        let line = Style { fill: Some((CYAN, 1.0)), fill_to: Some(MAGENTA), glow: Some((CYAN, 5.0, 0.8)), ..Default::default() };
        put(&render_box(160, 52, 8.0, 10.0, &btn), 20, 10);
        put(&render_box(180, 52, 10.0, 10.0, &primary), 200, 10);
        put(&render_box(160, 52, 10.0, 10.0, &add), 400, 10);
        put(&render_box(300, 56, 14.0, 11.0, &entry), 20, 80);
        put(&render_box(300, 48, 10.0, 8.0, &sel), 360, 80);
        put(&render_box(130, 40, 8.0, 20.0, &pill), 20, 160);
        put(&render_box(20, 20, 1.0, 10.0, &badge), 180, 170);
        put(&render_box(34, 20, 1.0, 10.0, &badge), 220, 170);
        put(&render_box(200, 20, 8.0, 2.0, &line), 300, 168);
        let mut out = format!("P6\n{} {}\n255\n", bw, bh).into_bytes();
        for p in &canvas {
            out.extend_from_slice(p);
        }
        std::fs::write("/tmp/fx_sheet.ppm", out).unwrap();
    }
}
