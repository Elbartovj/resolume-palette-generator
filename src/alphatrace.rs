//! Mode « Alpha click » : dégradé d'alpha le long d'un tracé fait à la souris sur la palette.

use crate::color::Rgba;
use egui::Pos2;

/// Où se trouve la partie transparente du dégradé.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Sens {
    /// Transparent au début du tracé, opaque à la fin.
    Debut,
    /// Opaque au début, transparent à la fin.
    Fin,
    /// Transparent aux deux bouts, opaque au milieu.
    Bords,
    /// Transparent au milieu, opaque aux deux bouts.
    Centre,
}

impl Sens {
    pub const ALL: [Sens; 4] = [Sens::Debut, Sens::Fin, Sens::Bords, Sens::Centre];

    pub fn label(self) -> &'static str {
        match self {
            Sens::Debut => tr!("Transparent → opaque", "Transparent → opaque", "Transparente → opaca"),
            Sens::Fin => tr!("Opaque → transparent", "Opaque → transparent", "Opaca → transparente"),
            Sens::Bords => tr!("Depuis les bords", "From both ends", "Das pontas"),
            Sens::Centre => tr!("Depuis le centre", "From the center", "Do centro"),
        }
    }

    pub fn tip(self) -> &'static str {
        match self {
            Sens::Debut => tr!(
                "La première case du tracé est transparente, l'alpha remonte jusqu'à la dernière",
                "The first traced cell is transparent, the alpha rises up to the last one",
                "A primeira casa do traçado é transparente, o alfa sobe até a última"
            ),
            Sens::Fin => tr!(
                "La dernière case du tracé est transparente",
                "The last traced cell is transparent",
                "A última casa do traçado é transparente"
            ),
            Sens::Bords => tr!(
                "Transparent aux deux bouts du tracé, opaque au milieu",
                "Transparent at both ends of the trace, opaque in the middle",
                "Transparente nas duas pontas do traçado, opaca no meio"
            ),
            Sens::Centre => tr!(
                "Transparent au milieu du tracé, opaque aux deux bouts",
                "Transparent in the middle of the trace, opaque at both ends",
                "Transparente no meio do traçado, opaca nas duas pontas"
            ),
        }
    }
}

/// Façon dont l'alpha remonte le long du dégradé.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Courbe {
    Lineaire,
    Douce,
    Lente,
}

impl Courbe {
    pub const ALL: [Courbe; 3] = [Courbe::Lineaire, Courbe::Douce, Courbe::Lente];

    pub fn label(self) -> &'static str {
        match self {
            Courbe::Lineaire => tr!("Linéaire", "Linear", "Linear"),
            Courbe::Douce => tr!("Douce", "Smooth", "Suave"),
            Courbe::Lente => tr!("Lente", "Slow", "Lenta"),
        }
    }

    pub fn tip(self) -> &'static str {
        match self {
            Courbe::Lineaire => tr!("L'alpha monte régulièrement", "The alpha rises evenly", "O alfa sobe de forma regular"),
            Courbe::Douce => tr!(
                "Départ et arrivée en douceur (courbe en S)",
                "Eases in and out (S curve)",
                "Início e fim suaves (curva em S)"
            ),
            Courbe::Lente => tr!(
                "Reste transparent plus longtemps puis remonte vite",
                "Stays transparent longer, then rises fast",
                "Fica transparente por mais tempo e depois sobe rápido"
            ),
        }
    }

    fn apply(self, w: f32) -> f32 {
        match self {
            Courbe::Lineaire => w,
            Courbe::Douce => w * w * (3.0 - 2.0 * w),
            Courbe::Lente => w * w,
        }
    }
}

/// Tracé en cours ou dernier tracé, encore réglable.
pub struct Trace {
    /// Cases traversées, dans l'ordre de passage (une case n'y figure qu'une fois).
    pub cells: Vec<usize>,
    /// Alpha de chaque couleur de la palette avant le tracé.
    pub orig: Vec<u8>,
    /// Couleurs après la dernière application : si la palette change autrement, le tracé est oublié.
    pub applied: Vec<Rgba>,
    /// Longueur du dégradé en cases (None = automatique : il finit pile sur la case la plus opaque).
    pub longueur: Option<f32>,
    /// Bouton de la souris encore enfoncé.
    pub dessin: bool,
    pub last_pos: Option<Pos2>,
}

impl Trace {
    pub fn new(keys: &[Rgba]) -> Self {
        Trace {
            cells: vec![],
            orig: keys.iter().map(|c| c[3]).collect(),
            applied: keys.to_vec(),
            longueur: None,
            dessin: true,
            last_pos: None,
        }
    }

    /// Ajoute une case au tracé, sauf si on y est déjà passé.
    pub fn push(&mut self, i: usize) {
        if !self.cells.contains(&i) {
            self.cells.push(i);
        }
    }

    /// Longueur réellement utilisée, en cases.
    pub fn longueur(&self, sens: Sens) -> f32 {
        self.longueur.unwrap_or_else(|| longueur_auto(sens, self.cells.len()))
    }

    /// Recalcule l'alpha des couleurs à partir des alphas d'origine.
    pub fn appliquer(&mut self, keys: &mut [Rgba], sens: Sens, intensite: f32, courbe: Courbe) {
        for (k, &a) in keys.iter_mut().zip(&self.orig) {
            k[3] = a;
        }
        let n = self.cells.len();
        let l = self.longueur(sens).max(0.01);
        for (rang, &c) in self.cells.iter().enumerate() {
            if let (Some(k), Some(&a)) = (keys.get_mut(c), self.orig.get(c)) {
                let w = (distance(sens, rang, n) / l).clamp(0.0, 1.0);
                k[3] = alpha(a, w, intensite, courbe);
            }
        }
        self.applied = keys.to_vec();
    }
}

/// Distance (en cases) d'une case du tracé à la partie la plus transparente.
pub fn distance(sens: Sens, i: usize, n: usize) -> f32 {
    let last = n.saturating_sub(1);
    match sens {
        Sens::Debut => i as f32,
        Sens::Fin => last.saturating_sub(i) as f32,
        Sens::Bords => i.min(last.saturating_sub(i)) as f32,
        Sens::Centre => {
            // Avec un nombre pair de cases, les deux cases du milieu sont transparentes.
            let k = (2 * i as i64 - last as i64).abs();
            ((k - (last % 2) as i64) / 2) as f32
        }
    }
}

/// Longueur qui fait finir le dégradé pile sur la case la plus éloignée.
pub fn longueur_auto(sens: Sens, n: usize) -> f32 {
    (0..n).map(|i| distance(sens, i, n)).fold(0.0, f32::max).max(1.0)
}

/// Alpha d'une case : w = 0 au plus transparent, 1 à l'opaque (= alpha d'origine).
pub fn alpha(orig: u8, w: f32, intensite: f32, courbe: Courbe) -> u8 {
    let f = 1.0 - intensite.clamp(0.0, 1.0) * (1.0 - courbe.apply(w.clamp(0.0, 1.0)));
    (orig as f32 * f + 0.5).clamp(0.0, 255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distances() {
        let d: Vec<f32> = (0..5).map(|i| distance(Sens::Debut, i, 5)).collect();
        assert_eq!(d, [0.0, 1.0, 2.0, 3.0, 4.0]);
        let d: Vec<f32> = (0..5).map(|i| distance(Sens::Fin, i, 5)).collect();
        assert_eq!(d, [4.0, 3.0, 2.0, 1.0, 0.0]);
        let d: Vec<f32> = (0..5).map(|i| distance(Sens::Bords, i, 5)).collect();
        assert_eq!(d, [0.0, 1.0, 2.0, 1.0, 0.0]);
        let d: Vec<f32> = (0..5).map(|i| distance(Sens::Centre, i, 5)).collect();
        assert_eq!(d, [2.0, 1.0, 0.0, 1.0, 2.0]);
        let d: Vec<f32> = (0..4).map(|i| distance(Sens::Centre, i, 4)).collect();
        assert_eq!(d, [1.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn degrade() {
        let mut keys: Vec<Rgba> = vec![[10, 20, 30, 255]; 6];
        let mut t = Trace::new(&keys);
        for i in [1, 2, 3, 2, 4] {
            t.push(i);
        }
        assert_eq!(t.cells, [1, 2, 3, 4]);
        t.appliquer(&mut keys, Sens::Debut, 1.0, Courbe::Lineaire);
        let a: Vec<u8> = keys.iter().map(|k| k[3]).collect();
        assert_eq!(a, [255, 0, 85, 170, 255, 255]);
        // Longueur raccourcie : opaque dès la 2e case.
        t.longueur = Some(1.0);
        t.appliquer(&mut keys, Sens::Debut, 0.5, Courbe::Lineaire);
        let a: Vec<u8> = keys.iter().map(|k| k[3]).collect();
        assert_eq!(a, [255, 128, 255, 255, 255, 255]);
    }
}
