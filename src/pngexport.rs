//! Export de la palette en image PNG.

use crate::color::{resample, resample_alpha, Rgb, Space};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Cases de couleur en grille.
    Swatches,
    /// Une colonne de pixels par couleur (N×hauteur) : pratique comme LUT / gradient map.
    Strip,
    /// Dégradé lissé sur une largeur donnée.
    Gradient,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Swatches, Kind::Strip, Kind::Gradient];
    pub fn label(self) -> &'static str {
        match self {
            Kind::Swatches => tr!("Nuancier (cases)", "Swatches (squares)", "Amostras (quadrados)"),
            Kind::Strip => tr!("Bande 1 px par couleur (LUT)", "Strip, 1 px per color (LUT)", "Faixa de 1 px por cor (LUT)"),
            Kind::Gradient => tr!("Dégradé lissé", "Smooth gradient", "Degradê suave"),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Opts {
    pub kind: Kind,
    /// Taille d'une case (nuancier).
    pub cell: u32,
    /// Nombre de colonnes (nuancier).
    pub cols: u32,
    /// Largeur (dégradé).
    pub width: u32,
    /// Hauteur (bande et dégradé).
    pub height: u32,
}

impl Default for Opts {
    fn default() -> Self {
        Opts { kind: Kind::Swatches, cell: 64, cols: 16, width: 1024, height: 64 }
    }
}

impl Opts {
    pub fn size(&self, n: usize) -> (u32, u32) {
        let n = n.max(1) as u32;
        match self.kind {
            Kind::Swatches => {
                let cols = self.cols.clamp(1, n);
                (cols * self.cell, n.div_ceil(cols) * self.cell)
            }
            Kind::Strip => (n, self.height.max(1)),
            Kind::Gradient => (self.width.max(2), self.height.max(1)),
        }
    }
}

/// Rend la palette en image RVBA (`alphas` : opacité de chaque couleur, 255 si absente).
pub fn render(pal: &[Rgb], alphas: &[u8], o: &Opts, space: Space) -> image::RgbaImage {
    let (w, h) = o.size(pal.len());
    let pal: Vec<Rgb> = if pal.is_empty() { vec![[0, 0, 0]] } else { pal.to_vec() };
    let alphas: Vec<u8> = (0..pal.len()).map(|i| alphas.get(i).copied().unwrap_or(255)).collect();
    let px = |c: Rgb, a: u8| image::Rgba([c[0], c[1], c[2], a]);
    match o.kind {
        Kind::Swatches => {
            let cols = o.cols.clamp(1, pal.len() as u32);
            // Cases au-delà de la dernière couleur : gris sombre.
            image::RgbaImage::from_fn(w, h, |x, y| {
                let i = ((y / o.cell) * cols + x / o.cell) as usize;
                match pal.get(i) {
                    Some(&c) => px(c, alphas[i]),
                    None => px([24, 24, 24], 255),
                }
            })
        }
        Kind::Strip => image::RgbaImage::from_fn(w, h, |x, _| px(pal[x as usize], alphas[x as usize])),
        Kind::Gradient => {
            let row = resample(&pal, w as usize, space, false);
            let ra = resample_alpha(&alphas, w as usize, false);
            image::RgbaImage::from_fn(w, h, |x, _| px(row[x as usize], ra[x as usize]))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_pixels() {
        let pal = vec![[255, 0, 0], [0, 255, 0], [0, 0, 255]];
        let o = Opts { kind: Kind::Strip, height: 1, ..Default::default() };
        let al = [255, 128, 0];
        let img = render(&pal, &al, &o, Space::Oklab);
        assert_eq!(img.dimensions(), (3, 1));
        assert_eq!(img.get_pixel(1, 0).0, [0, 255, 0, 128]);

        let o = Opts { kind: Kind::Swatches, cell: 10, cols: 2, ..Default::default() };
        let img = render(&pal, &al, &o, Space::Oklab);
        assert_eq!(img.dimensions(), (20, 20));
        assert_eq!(img.get_pixel(15, 5).0, [0, 255, 0, 128]);
        assert_eq!(img.get_pixel(5, 15).0, [0, 0, 255, 0]);

        let o = Opts { kind: Kind::Gradient, width: 100, height: 4, ..Default::default() };
        let img = render(&pal, &[], &o, Space::Oklab);
        assert_eq!(img.get_pixel(0, 0).0, [255, 0, 0, 255]);
        assert_eq!(img.get_pixel(99, 3).0, [0, 0, 255, 255]);
    }
}
