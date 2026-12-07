//! Export de la palette en image PNG.

use crate::color::{resample, Rgb, Space};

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

/// Rend la palette en image RVB.
pub fn render(pal: &[Rgb], o: &Opts, space: Space) -> image::RgbImage {
    let (w, h) = o.size(pal.len());
    let pal: Vec<Rgb> = if pal.is_empty() { vec![[0, 0, 0]] } else { pal.to_vec() };
    match o.kind {
        Kind::Swatches => {
            let cols = o.cols.clamp(1, pal.len() as u32);
            // Cases au-delà de la dernière couleur : gris sombre.
            image::RgbImage::from_fn(w, h, |x, y| {
                let i = ((y / o.cell) * cols + x / o.cell) as usize;
                image::Rgb(pal.get(i).copied().unwrap_or([24, 24, 24]))
            })
        }
        Kind::Strip => image::RgbImage::from_fn(w, h, |x, _| image::Rgb(pal[x as usize])),
        Kind::Gradient => {
            let row = resample(&pal, w as usize, space, false);
            image::RgbImage::from_fn(w, h, |x, _| image::Rgb(row[x as usize]))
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
        let img = render(&pal, &o, Space::Oklab);
        assert_eq!(img.dimensions(), (3, 1));
        assert_eq!(img.get_pixel(1, 0).0, [0, 255, 0]);

        let o = Opts { kind: Kind::Swatches, cell: 10, cols: 2, ..Default::default() };
        let img = render(&pal, &o, Space::Oklab);
        assert_eq!(img.dimensions(), (20, 20));
        assert_eq!(img.get_pixel(15, 5).0, [0, 255, 0]);
        assert_eq!(img.get_pixel(5, 15).0, [0, 0, 255]);

        let o = Opts { kind: Kind::Gradient, width: 100, height: 4, ..Default::default() };
        let img = render(&pal, &o, Space::Oklab);
        assert_eq!(img.get_pixel(0, 0).0, [255, 0, 0]);
        assert_eq!(img.get_pixel(99, 3).0, [0, 0, 255]);
    }
}
