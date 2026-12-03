//! Icône de l'appli, dessinée par le code : un œil à grosse pupille dont
//! l'iris est une roue des couleurs, sur un carré arrondi sombre.
//! Sert à la fois à la fenêtre (main.rs) et au .ico de l'exe (build.rs).

fn hsv(h: f32, s: f32, v: f32) -> [f32; 3] {
    let h = h.rem_euclid(360.0) / 60.0;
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
    [r + m, g + m, b + m]
}

/// Couleur (RVB 0–1, alpha 0–1) au point (x, y) dans [-1, 1]².
fn shade(x: f32, y: f32) -> ([f32; 3], f32) {
    // Fond : carré arrondi.
    let (hw, r) = (0.94f32, 0.36f32);
    let qx = (x.abs() - (hw - r)).max(0.0);
    let qy = (y.abs() - (hw - r)).max(0.0);
    if (qx * qx + qy * qy).sqrt() > r {
        return ([0.0; 3], 0.0);
    }
    let mut col = [0.13, 0.13, 0.13];

    // Œil en amande : intersection de deux disques.
    let (c, rr) = (0.4224f32, 0.9224f32);
    let d1 = (x * x + (y - c) * (y - c)).sqrt();
    let d2 = (x * x + (y + c) * (y + c)).sqrt();
    let eye = d1.max(d2) - rr; // < 0 dedans
    if eye < 0.07 {
        col = [0.04, 0.04, 0.04]; // contour
    }
    if eye < 0.0 {
        col = [0.95, 0.95, 0.95]; // blanc de l'œil
        let d = (x * x + y * y).sqrt();
        if d < 0.50 {
            col = [0.05, 0.05, 0.05]; // bord de l'iris
        }
        if d < 0.46 {
            // Iris : roue des couleurs, plus sombre vers le centre.
            let a = (-y).atan2(x).to_degrees();
            let k = 0.75 + 0.25 * (d / 0.46);
            col = hsv(a, 0.85, k);
        }
        if d < 0.30 {
            col = [0.02, 0.02, 0.02]; // grosse pupille
        }
        let (hx, hy) = (x + 0.13, y + 0.13);
        if (hx * hx + hy * hy).sqrt() < 0.085 {
            col = [1.0, 1.0, 1.0]; // reflet
        }
    }
    (col, 1.0)
}

/// Image RVBA (non prémultipliée) de `size`×`size`, suréchantillonnée 4×4.
pub fn render(size: u32) -> Vec<u8> {
    const SS: u32 = 4;
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for py in 0..size {
        for px in 0..size {
            let mut acc = [0.0f32; 3];
            let mut a = 0.0;
            for sy in 0..SS {
                for sx in 0..SS {
                    let x = ((px * SS + sx) as f32 + 0.5) / (size * SS) as f32 * 2.0 - 1.0;
                    let y = ((py * SS + sy) as f32 + 0.5) / (size * SS) as f32 * 2.0 - 1.0;
                    let (c, al) = shade(x, y);
                    for i in 0..3 {
                        acc[i] += c[i] * al;
                    }
                    a += al;
                }
            }
            let n = (SS * SS) as f32;
            let alpha = a / n;
            for v in acc {
                let c = if a > 0.0 { v / a } else { 0.0 };
                out.push((c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
            }
            out.push((alpha * 255.0 + 0.5) as u8);
        }
    }
    out
}

/// Fichier .ico (images BMP 32 bits) avec les tailles données.
#[allow(dead_code)]
pub fn ico(sizes: &[u32]) -> Vec<u8> {
    let images: Vec<Vec<u8>> = sizes
        .iter()
        .map(|&s| {
            let rgba = render(s);
            let mut b = Vec::new();
            let mask_row = s.div_ceil(32) * 4;
            let img_len = s * s * 4 + mask_row * s;
            for v in [40u32, s, s * 2] {
                b.extend_from_slice(&v.to_le_bytes());
            }
            b.extend_from_slice(&1u16.to_le_bytes()); // plans
            b.extend_from_slice(&32u16.to_le_bytes()); // bits
            for v in [0u32, img_len, 0, 0, 0, 0] {
                b.extend_from_slice(&v.to_le_bytes());
            }
            for y in (0..s).rev() {
                for x in 0..s {
                    let i = ((y * s + x) * 4) as usize;
                    b.extend_from_slice(&[rgba[i + 2], rgba[i + 1], rgba[i], rgba[i + 3]]);
                }
            }
            b.extend(std::iter::repeat_n(0u8, (mask_row * s) as usize));
            b
        })
        .collect();
    let mut out = Vec::new();
    out.extend_from_slice(&[0, 0, 1, 0]);
    out.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * sizes.len() as u32;
    for (&s, img) in sizes.iter().zip(&images) {
        let d = if s >= 256 { 0 } else { s as u8 };
        out.extend_from_slice(&[d, d, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&(img.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += img.len() as u32;
    }
    for img in images {
        out.extend(img);
    }
    out
}
