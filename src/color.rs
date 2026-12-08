//! Conversions de couleurs, interpolation et ré-échantillonnage de palettes.

use std::sync::OnceLock;

pub type Rgb = [u8; 3];
/// Couleur avec opacité (alpha 0 = transparent, 255 = opaque).
pub type Rgba = [u8; 4];

pub fn rgb(c: Rgba) -> Rgb {
    [c[0], c[1], c[2]]
}

pub fn opaque(c: Rgb) -> Rgba {
    [c[0], c[1], c[2], 255]
}

fn lin_lut() -> &'static [f32; 256] {
    static LUT: OnceLock<[f32; 256]> = OnceLock::new();
    LUT.get_or_init(|| {
        let mut t = [0.0; 256];
        for (i, v) in t.iter_mut().enumerate() {
            let c = i as f32 / 255.0;
            *v = if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
        }
        t
    })
}

pub fn s2l(c: u8) -> f32 {
    lin_lut()[c as usize]
}

pub fn l2s(x: f32) -> u8 {
    let x = x.clamp(0.0, 1.0);
    let c = if x <= 0.003_130_8 { x * 12.92 } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 };
    (c * 255.0 + 0.5).clamp(0.0, 255.0) as u8
}

pub fn to_oklab(c: Rgb) -> [f32; 3] {
    let (r, g, b) = (s2l(c[0]), s2l(c[1]), s2l(c[2]));
    let l = 0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b;
    let m = 0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b;
    let s = 0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b;
    let (l, m, s) = (l.cbrt(), m.cbrt(), s.cbrt());
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

pub fn from_oklab(c: [f32; 3]) -> Rgb {
    let l_ = c[0] + 0.396_337_78 * c[1] + 0.215_803_76 * c[2];
    let m_ = c[0] - 0.105_561_346 * c[1] - 0.063_854_17 * c[2];
    let s_ = c[0] - 0.089_484_18 * c[1] - 1.291_485_5 * c[2];
    let (l, m, s) = (l_ * l_ * l_, m_ * m_ * m_, s_ * s_ * s_);
    [
        l2s(4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s),
        l2s(-1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s),
        l2s(-0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s),
    ]
}

/// HSV : h en degrés [0, 360), s et v dans [0, 1].
pub fn to_hsv(c: Rgb) -> [f32; 3] {
    let r = c[0] as f32 / 255.0;
    let g = c[1] as f32 / 255.0;
    let b = c[2] as f32 / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d <= 1e-6 {
        0.0
    } else if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    let s = if max <= 1e-6 { 0.0 } else { d / max };
    [h.rem_euclid(360.0), s, max]
}

pub fn from_hsv(h: f32, s: f32, v: f32) -> Rgb {
    let h = h.rem_euclid(360.0) / 60.0;
    let s = s.clamp(0.0, 1.0);
    let v = v.clamp(0.0, 1.0);
    let c = v * s;
    let x = c * (1.0 - ((h % 2.0) - 1.0).abs());
    let (r, g, b) = match h as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    let f = |u: f32| ((u + m) * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
    [f(r), f(g), f(b)]
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Space {
    Oklab,
    Rgb,
    Hsv,
}

impl Space {
    pub const ALL: [Space; 3] = [Space::Oklab, Space::Rgb, Space::Hsv];
    pub fn label(self) -> &'static str {
        match self {
            Space::Oklab => tr!("OKLab (perceptuel)", "OKLab (perceptual)", "OKLab (perceptual)"),
            Space::Rgb => tr!("RVB", "RGB", "RGB"),
            Space::Hsv => tr!("TSV (teinte)", "HSV (hue)", "HSV (matiz)"),
        }
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn mix(a: Rgb, b: Rgb, t: f32, space: Space) -> Rgb {
    match space {
        Space::Rgb => [
            l2s(lerp(s2l(a[0]), s2l(b[0]), t)),
            l2s(lerp(s2l(a[1]), s2l(b[1]), t)),
            l2s(lerp(s2l(a[2]), s2l(b[2]), t)),
        ],
        Space::Oklab => {
            let (x, y) = (to_oklab(a), to_oklab(b));
            from_oklab([lerp(x[0], y[0], t), lerp(x[1], y[1], t), lerp(x[2], y[2], t)])
        }
        Space::Hsv => {
            let (x, y) = (to_hsv(a), to_hsv(b));
            // Une couleur grise n'a pas de teinte : on garde celle de l'autre.
            let hx = if x[1] < 0.02 { y[0] } else { x[0] };
            let hy = if y[1] < 0.02 { x[0] } else { y[0] };
            let mut d = hy - hx;
            if d > 180.0 {
                d -= 360.0;
            } else if d < -180.0 {
                d += 360.0;
            }
            from_hsv(hx + d * t, lerp(x[1], y[1], t), lerp(x[2], y[2], t))
        }
    }
}

/// Ré-échantillonne une suite de couleurs clés en `n` couleurs.
pub fn resample(keys: &[Rgb], n: usize, space: Space, steps: bool) -> Vec<Rgb> {
    if keys.is_empty() || n == 0 {
        return vec![[0, 0, 0]; n];
    }
    if keys.len() == n {
        return keys.to_vec();
    }
    if keys.len() == 1 {
        return vec![keys[0]; n];
    }
    let k = keys.len();
    (0..n)
        .map(|i| {
            if steps {
                keys[(i * k / n).min(k - 1)]
            } else if n == 1 {
                keys[0]
            } else {
                let t = i as f32 / (n - 1) as f32 * (k - 1) as f32;
                let j = (t.floor() as usize).min(k - 2);
                mix(keys[j], keys[j + 1], t - j as f32, space)
            }
        })
        .collect()
}

/// Ré-échantillonne les opacités des couleurs clés (mêmes positions que `resample`,
/// interpolation linéaire).
pub fn resample_alpha(keys: &[u8], n: usize, steps: bool) -> Vec<u8> {
    if keys.is_empty() || n == 0 {
        return vec![255; n];
    }
    if keys.len() == n {
        return keys.to_vec();
    }
    if keys.len() == 1 {
        return vec![keys[0]; n];
    }
    let k = keys.len();
    (0..n)
        .map(|i| {
            if steps {
                keys[(i * k / n).min(k - 1)]
            } else if n == 1 {
                keys[0]
            } else {
                let t = i as f32 / (n - 1) as f32 * (k - 1) as f32;
                let j = (t.floor() as usize).min(k - 2);
                (lerp(keys[j] as f32, keys[j + 1] as f32, t - j as f32) + 0.5).clamp(0.0, 255.0) as u8
            }
        })
        .collect()
}

pub fn hex(c: Rgb) -> String {
    format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

/// #RRGGBB si la couleur est opaque, sinon #RRGGBBAA.
pub fn hex_a(c: Rgb, a: u8) -> String {
    if a == 255 {
        hex(c)
    } else {
        format!("{}{:02X}", hex(c), a)
    }
}

/// Code hex avec alpha éventuel (#RRGGBB → opaque, #RRGGBBAA).
pub fn parse_hex_rgba(s: &str) -> Option<Rgba> {
    let s = s.trim().trim_start_matches('#');
    let s = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")).unwrap_or(s);
    if (s.len() != 6 && s.len() != 8) || !s.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let v = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).ok();
    let a = if s.len() == 8 { v(6)? } else { 255 };
    Some([v(0)?, v(2)?, v(4)?, a])
}

pub fn parse_hex(s: &str) -> Option<Rgb> {
    parse_hex_rgba(s).map(rgb)
}

/// Trouve tous les codes hex (#RRGGBB, 0xRRGGBB, RRGGBBAA) d'un texte, alpha compris.
pub fn parse_hex_list(text: &str) -> Vec<Rgba> {
    text.split(|c: char| !c.is_ascii_alphanumeric() && c != '#')
        .filter_map(parse_hex_rgba)
        .collect()
}

pub fn luma(c: Rgb) -> f32 {
    to_oklab(c)[0]
}

/// Teinte OKLab (degrés) et chroma.
pub fn hue_chroma(c: Rgb) -> (f32, f32) {
    let l = to_oklab(c);
    (l[2].atan2(l[1]).to_degrees().rem_euclid(360.0), (l[1] * l[1] + l[2] * l[2]).sqrt())
}

// ---------------------------------------------------------------------------
// Roue « artistique » RYB (comme Adobe Color) : on déforme l'angle de teinte.
const RYB: [(f32, f32); 25] = [
    (0.0, 0.0),
    (15.0, 8.0),
    (30.0, 17.0),
    (45.0, 26.0),
    (60.0, 34.0),
    (75.0, 41.0),
    (90.0, 48.0),
    (105.0, 54.0),
    (120.0, 60.0),
    (135.0, 81.0),
    (150.0, 103.0),
    (165.0, 123.0),
    (180.0, 138.0),
    (195.0, 155.0),
    (210.0, 171.0),
    (225.0, 187.0),
    (240.0, 204.0),
    (255.0, 219.0),
    (270.0, 234.0),
    (285.0, 251.0),
    (300.0, 267.0),
    (315.0, 282.0),
    (330.0, 298.0),
    (345.0, 329.0),
    (360.0, 360.0),
];

fn table(h: f32, from: usize, to: usize) -> f32 {
    let h = h.rem_euclid(360.0);
    for w in RYB.windows(2) {
        let (a, b) = (w[0], w[1]);
        let (a0, b0) = ([a.0, a.1][from], [b.0, b.1][from]);
        if h >= a0 && h <= b0 {
            let t = if b0 > a0 { (h - a0) / (b0 - a0) } else { 0.0 };
            let (a1, b1) = ([a.0, a.1][to], [b.0, b.1][to]);
            return a1 + (b1 - a1) * t;
        }
    }
    h
}

/// Angle de la roue RYB → teinte RVB.
pub fn ryb_to_rgb_hue(h: f32) -> f32 {
    table(h, 0, 1)
}

/// Teinte RVB → angle de la roue RYB.
pub fn rgb_to_ryb_hue(h: f32) -> f32 {
    table(h, 1, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oklab_roundtrip() {
        for c in [[0, 0, 0], [255, 255, 255], [49, 66, 144], [240, 211, 45], [171, 58, 44]] {
            let r = from_oklab(to_oklab(c));
            for i in 0..3 {
                assert!((r[i] as i32 - c[i] as i32).abs() <= 1, "{c:?} -> {r:?}");
            }
        }
    }

    #[test]
    fn hsv_roundtrip() {
        for c in [[10, 200, 30], [255, 0, 128], [12, 12, 12], [100, 150, 250]] {
            let h = to_hsv(c);
            let r = from_hsv(h[0], h[1], h[2]);
            for i in 0..3 {
                assert!((r[i] as i32 - c[i] as i32).abs() <= 1, "{c:?} -> {r:?}");
            }
        }
    }

    #[test]
    fn ryb_inverse() {
        for h in [0.0, 33.0, 90.0, 170.0, 250.0, 359.0] {
            assert!((rgb_to_ryb_hue(ryb_to_rgb_hue(h)) - h).abs() < 0.01);
        }
    }

    #[test]
    fn hex_parse() {
        assert_eq!(parse_hex("#314290"), Some([0x31, 0x42, 0x90]));
        assert_eq!(parse_hex("0x314290ff"), Some([0x31, 0x42, 0x90]));
        assert_eq!(parse_hex_list("#FF0000, 00ff00\n0x0000FFFF").len(), 3);
        assert_eq!(parse_hex_rgba("#11223380"), Some([0x11, 0x22, 0x33, 0x80]));
        assert_eq!(parse_hex_rgba("#112233"), Some([0x11, 0x22, 0x33, 255]));
        assert_eq!(hex_a([0x11, 0x22, 0x33], 0x80), "#11223380");
        assert_eq!(hex_a([0x11, 0x22, 0x33], 255), "#112233");
    }

    #[test]
    fn resample_alpha_ends() {
        let a = resample_alpha(&[0, 255], 3, false);
        assert_eq!(a, vec![0, 128, 255]);
        assert_eq!(resample_alpha(&[10, 200], 4, true), vec![10, 10, 200, 200]);
    }

    #[test]
    fn resample_ends() {
        let p = resample(&[[0, 0, 0], [255, 255, 255]], 5, Space::Oklab, false);
        assert_eq!(p[0], [0, 0, 0]);
        assert_eq!(p[4], [255, 255, 255]);
    }
}
