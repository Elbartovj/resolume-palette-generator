//! Extraction automatique d'une palette depuis une image, et échantillonnage le long d'une ligne.

use crate::color::{from_oklab, hue_chroma, to_oklab, Rgb};

/// Image RVB 8 bits en mémoire.
pub struct Img {
    pub w: u32,
    pub h: u32,
    pub rgb: Vec<u8>,
}

impl Img {
    pub fn px(&self, x: u32, y: u32) -> Rgb {
        let i = ((y * self.w + x) * 3) as usize;
        [self.rgb[i], self.rgb[i + 1], self.rgb[i + 2]]
    }

    /// Lecture bilinéaire, coordonnées en pixels (centre du pixel = +0,5).
    pub fn sample(&self, x: f32, y: f32) -> Rgb {
        let x = (x - 0.5).clamp(0.0, (self.w - 1) as f32);
        let y = (y - 0.5).clamp(0.0, (self.h - 1) as f32);
        let (x0, y0) = (x.floor() as u32, y.floor() as u32);
        let (x1, y1) = ((x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1));
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let (a, b, c, d) = (self.px(x0, y0), self.px(x1, y0), self.px(x0, y1), self.px(x1, y1));
        let mut o = [0u8; 3];
        for i in 0..3 {
            let top = a[i] as f32 + (b[i] as f32 - a[i] as f32) * fx;
            let bot = c[i] as f32 + (d[i] as f32 - c[i] as f32) * fx;
            o[i] = (top + (bot - top) * fy + 0.5) as u8;
        }
        o
    }

    /// `count` couleurs prises régulièrement de `a` à `b`.
    #[allow(dead_code)]
    pub fn sample_line(&self, a: [f32; 2], b: [f32; 2], count: usize) -> Vec<Rgb> {
        self.sample_path(&[a, b], count)
    }

    /// `count` couleurs prises à intervalles réguliers le long d'un tracé (lasso).
    pub fn sample_path(&self, pts: &[[f32; 2]], count: usize) -> Vec<Rgb> {
        path_points(pts, count).iter().map(|p| self.sample(p[0], p[1])).collect()
    }
}

/// Longueur d'un tracé.
pub fn path_len(pts: &[[f32; 2]]) -> f32 {
    pts.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum()
}

/// `count` points répartis à distance égale le long du tracé.
pub fn path_points(pts: &[[f32; 2]], count: usize) -> Vec<[f32; 2]> {
    let Some(&first) = pts.first() else { return vec![] };
    let total = path_len(pts);
    if pts.len() < 2 || total <= 1e-6 || count < 2 {
        return vec![first; count];
    }
    let mut out = Vec::with_capacity(count);
    let mut seg = 0;
    let mut seg_start = 0.0; // distance au début du segment courant
    for i in 0..count {
        let d = total * i as f32 / (count - 1) as f32;
        loop {
            let (a, b) = (pts[seg], pts[seg + 1]);
            let l = (b[0] - a[0]).hypot(b[1] - a[1]);
            if d <= seg_start + l || seg + 2 >= pts.len() {
                let t = if l > 1e-6 { ((d - seg_start) / l).clamp(0.0, 1.0) } else { 0.0 };
                out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
                break;
            }
            seg_start += l;
            seg += 1;
        }
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Method {
    /// k-means : les couleurs les plus présentes.
    Dominant,
    /// Points les plus éloignés : couleurs variées, accents compris.
    Varied,
}

impl Method {
    pub const ALL: [Method; 2] = [Method::Dominant, Method::Varied];
    pub fn label(self) -> &'static str {
        match self {
            Method::Dominant => tr!("Dominantes", "Dominant", "Dominantes"),
            Method::Varied => tr!("Variées", "Varied", "Variadas"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sort {
    Frequency,
    Luminance,
    Hue,
}

impl Sort {
    pub const ALL: [Sort; 3] = [Sort::Luminance, Sort::Hue, Sort::Frequency];
    pub fn label(self) -> &'static str {
        match self {
            Sort::Frequency => tr!("Fréquence", "Frequency", "Frequência"),
            Sort::Luminance => tr!("Luminosité", "Brightness", "Brilho"),
            Sort::Hue => tr!("Teinte", "Hue", "Matiz"),
        }
    }
}

pub struct Extracted {
    pub colors: Vec<Rgb>,
    /// Pixel de l'image le plus proche de chaque couleur (pour les repères).
    pub pos: Vec<[f32; 2]>,
}

fn d2(a: &[f32; 3], b: &[f32; 3]) -> f32 {
    let (x, y, z) = (a[0] - b[0], a[1] - b[1], a[2] - b[2]);
    x * x + y * y + z * z
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
}

const MAX_SAMPLES: usize = 30_000;

pub fn extract(img: &Img, k: usize, method: Method, sort: Sort) -> Extracted {
    let k = k.max(1);
    // Échantillons sur une grille régulière.
    let total = (img.w as usize) * (img.h as usize);
    let step = ((total as f32 / MAX_SAMPLES as f32).sqrt().floor() as u32).max(1);
    let mut lab = Vec::new();
    let mut pos = Vec::new();
    let mut y = step / 2;
    while y < img.h {
        let mut x = step / 2;
        while x < img.w {
            lab.push(to_oklab(img.px(x, y)));
            pos.push([x as f32 + 0.5, y as f32 + 0.5]);
            x += step;
        }
        y += step;
    }
    let n = lab.len();
    if n == 0 {
        return Extracted { colors: vec![], pos: vec![] };
    }

    // Distance de chaque échantillon au centre le plus proche.
    let mut best = vec![f32::MAX; n];
    let mut centers: Vec<[f32; 3]> = Vec::with_capacity(k);
    let push = |c: [f32; 3], centers: &mut Vec<[f32; 3]>, best: &mut Vec<f32>| {
        for (b, l) in best.iter_mut().zip(&lab) {
            *b = b.min(d2(l, &c));
        }
        centers.push(c);
    };

    match method {
        Method::Dominant => {
            // k-means++ : premier centre au hasard, puis tirage pondéré par d².
            let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
            push(lab[(rng.next() * n as f32) as usize % n], &mut centers, &mut best);
            while centers.len() < k {
                let sum: f64 = best.iter().map(|&b| b as f64).sum();
                if sum <= 1e-12 {
                    break; // plus de couleurs distinctes
                }
                let mut r = rng.next() as f64 * sum;
                let mut pick = n - 1;
                for (i, &b) in best.iter().enumerate() {
                    r -= b as f64;
                    if r <= 0.0 {
                        pick = i;
                        break;
                    }
                }
                push(lab[pick], &mut centers, &mut best);
            }
            // Itérations de Lloyd.
            let mut assign = vec![usize::MAX; n];
            for _ in 0..20 {
                let mut changed = 0;
                let mut sums = vec![[0f32; 4]; centers.len()];
                for (i, l) in lab.iter().enumerate() {
                    let mut bi = 0;
                    let mut bd = f32::MAX;
                    for (j, c) in centers.iter().enumerate() {
                        let d = d2(l, c);
                        if d < bd {
                            bd = d;
                            bi = j;
                        }
                    }
                    if assign[i] != bi {
                        assign[i] = bi;
                        changed += 1;
                    }
                    let s = &mut sums[bi];
                    s[0] += l[0];
                    s[1] += l[1];
                    s[2] += l[2];
                    s[3] += 1.0;
                }
                for (c, s) in centers.iter_mut().zip(&sums) {
                    if s[3] > 0.0 {
                        *c = [s[0] / s[3], s[1] / s[3], s[2] / s[3]];
                    }
                }
                if changed * 1000 < n {
                    break;
                }
            }
        }
        Method::Varied => {
            // Départ : l'échantillon le plus proche de la couleur moyenne,
            // puis toujours le plus éloigné de ceux déjà pris.
            let mut m = [0f32; 3];
            for l in &lab {
                for i in 0..3 {
                    m[i] += l[i] / n as f32;
                }
            }
            let first = (0..n).min_by(|&a, &b| d2(&lab[a], &m).total_cmp(&d2(&lab[b], &m))).unwrap();
            push(lab[first], &mut centers, &mut best);
            while centers.len() < k {
                let (i, &bd) = best.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap();
                if bd <= 1e-7 {
                    break;
                }
                push(lab[i], &mut centers, &mut best);
            }
        }
    }

    // Poids (nombre d'échantillons) et pixel le plus proche de chaque centre.
    let mut count = vec![0usize; centers.len()];
    let mut near = vec![(f32::MAX, 0usize); centers.len()];
    for (i, l) in lab.iter().enumerate() {
        let mut bi = 0;
        let mut bd = f32::MAX;
        for (j, c) in centers.iter().enumerate() {
            let d = d2(l, c);
            if d < bd {
                bd = d;
                bi = j;
            }
        }
        count[bi] += 1;
        if bd < near[bi].0 {
            near[bi] = (bd, i);
        }
    }

    let mut items: Vec<(Rgb, [f32; 2], usize)> = centers
        .iter()
        .enumerate()
        .filter(|(j, _)| count[*j] > 0)
        .map(|(j, c)| (from_oklab(*c), pos[near[j].1], count[j]))
        .collect();
    match sort {
        Sort::Frequency => items.sort_by(|a, b| b.2.cmp(&a.2)),
        Sort::Luminance => items.sort_by(|a, b| crate::color::luma(a.0).total_cmp(&crate::color::luma(b.0))),
        Sort::Hue => sort_hue(&mut items, |t| t.0),
    }
    Extracted { colors: items.iter().map(|t| t.0).collect(), pos: items.iter().map(|t| t.1).collect() }
}

/// Tri par teinte ; les gris (peu de chroma) vont à la fin, du sombre au clair.
pub fn sort_hue<T>(v: &mut [T], f: impl Fn(&T) -> Rgb) {
    v.sort_by(|a, b| {
        let (ca, cb) = (f(a), f(b));
        let (ha, ka) = hue_chroma(ca);
        let (hb, kb) = hue_chroma(cb);
        let (ga, gb) = (ka < 0.03, kb < 0.03);
        match (ga, gb) {
            (true, true) => crate::color::luma(ca).total_cmp(&crate::color::luma(cb)),
            (true, false) => std::cmp::Ordering::Greater,
            (false, true) => std::cmp::Ordering::Less,
            _ => ha.total_cmp(&hb),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bars() -> Img {
        // 3 bandes : rouge, vert, bleu.
        let (w, h) = (90, 10);
        let mut rgb = vec![0; (w * h * 3) as usize];
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 3) as usize;
                rgb[i + (x / 30) as usize] = 255;
            }
        }
        Img { w, h, rgb }
    }

    #[test]
    fn finds_three_bars() {
        for m in Method::ALL {
            let e = extract(&bars(), 3, m, Sort::Hue);
            assert_eq!(e.colors.len(), 3, "{m:?}");
            for c in [[255, 0, 0], [0, 255, 0], [0, 0, 255]] {
                assert!(e.colors.iter().any(|x| x.iter().zip(c).all(|(a, b)| (*a as i32 - b).abs() <= 2)), "{m:?} {:?}", e.colors);
            }
        }
    }

    #[test]
    fn k_bigger_than_colors() {
        let e = extract(&bars(), 512, Method::Dominant, Sort::Frequency);
        assert_eq!(e.colors.len(), 3);
    }

    #[test]
    fn lasso_path() {
        // Tracé en L : 10 px à droite puis 10 px vers le bas, milieu au coin.
        let p = path_points(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]], 3);
        assert_eq!(p, vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]]);
        let s = bars().sample_path(&[[5.0, 5.0], [45.0, 5.0], [85.0, 5.0]], 3);
        assert_eq!(s, vec![[255, 0, 0], [0, 255, 0], [0, 0, 255]]);
    }

    #[test]
    fn line() {
        let s = bars().sample_line([0.5, 5.0], [89.5, 5.0], 3);
        assert_eq!(s, vec![[255, 0, 0], [0, 255, 0], [0, 0, 255]]);
    }

    #[test]
    fn speed_256() {
        let (w, h) = (1920u32, 1080u32);
        let mut rgb = Vec::with_capacity((w * h * 3) as usize);
        for y in 0..h {
            for x in 0..w {
                rgb.extend_from_slice(&[(x * 255 / w) as u8, (y * 255 / h) as u8, ((x ^ y) & 255) as u8]);
            }
        }
        let img = Img { w, h, rgb };
        for m in Method::ALL {
            let t = std::time::Instant::now();
            let e = extract(&img, 256, m, Sort::Hue);
            eprintln!("{m:?} : {} couleurs en {:?}", e.colors.len(), t.elapsed());
            assert!(e.colors.len() > 200);
        }
    }
}