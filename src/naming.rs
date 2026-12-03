//! Noms de palette aléatoires inspirés des couleurs : familles de teintes
//! dominantes + humeur (sombre, claire, vive, terne…).

use crate::color::{to_oklab, Rgb};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Tone {
    Dark,
    Light,
    Vivid,
    Muted,
    Mid,
}

/// Nom et genre (true = féminin).
type Noun = (&'static str, bool);

const RED: [Noun; 7] = [("Braise", true), ("Cerise", true), ("Volcan", false), ("Rubis", false), ("Grenade", true), ("Coquelicot", false), ("Incendie", false)];
const ORANGE: [Noun; 7] = [("Ambre", false), ("Crépuscule", false), ("Mandarine", true), ("Rouille", true), ("Cuivre", false), ("Safran", false), ("Abricot", false)];
const YELLOW: [Noun; 7] = [("Soleil", false), ("Citron", false), ("Miel", false), ("Or", false), ("Tournesol", false), ("Moutarde", true), ("Mimosa", false)];
const GREEN: [Noun; 7] = [("Jungle", true), ("Menthe", true), ("Mousse", true), ("Jade", false), ("Absinthe", true), ("Forêt", true), ("Lichen", false)];
const CYAN: [Noun; 6] = [("Lagon", false), ("Glacier", false), ("Turquoise", true), ("Écume", true), ("Lagune", true), ("Embrun", false)];
const BLUE: [Noun; 7] = [("Océan", false), ("Abysse", false), ("Saphir", false), ("Cobalt", false), ("Orage", false), ("Minuit", false), ("Indigo", false)];
const PURPLE: [Noun; 6] = [("Améthyste", true), ("Lavande", true), ("Orchidée", true), ("Aubergine", true), ("Prune", true), ("Violette", true)];
const PINK: [Noun; 6] = [("Flamant", false), ("Bonbon", false), ("Pivoine", true), ("Fuchsia", false), ("Framboise", true), ("Magnolia", false)];
const GRAY_DARK: [Noun; 6] = [("Ombre", true), ("Charbon", false), ("Encre", true), ("Nuit", true), ("Onyx", false), ("Fumée", true)];
const GRAY_LIGHT: [Noun; 6] = [("Brume", true), ("Neige", true), ("Nacre", true), ("Ivoire", false), ("Perle", true), ("Béton", false)];
const MULTI: [Noun; 6] = [("Prisme", false), ("Kaléidoscope", false), ("Arc-en-ciel", false), ("Carnaval", false), ("Spectre", false), ("Mirage", false)];

/// Familles chromatiques : centre de teinte OKLab (degrés) et mots.
const FAMILIES: [(f32, &[Noun]); 8] = [
    (25.0, &RED),
    (60.0, &ORANGE),
    (100.0, &YELLOW),
    (140.0, &GREEN),
    (200.0, &CYAN),
    (255.0, &BLUE),
    (305.0, &PURPLE),
    (345.0, &PINK),
];
const DARK_GRAY: usize = 8;
const LIGHT_GRAY: usize = 9;

fn words(f: usize) -> &'static [Noun] {
    match f {
        DARK_GRAY => &GRAY_DARK,
        LIGHT_GRAY => &GRAY_LIGHT,
        _ => FAMILIES[f].1,
    }
}

/// Adjectifs (masculin, féminin) par humeur.
fn adjectives(t: Tone) -> &'static [(&'static str, &'static str)] {
    match t {
        Tone::Dark => &[("nocturne", "nocturne"), ("profond", "profonde"), ("sombre", "sombre"), ("secret", "secrète"), ("lunaire", "lunaire")],
        Tone::Light => &[("aérien", "aérienne"), ("pastel", "pastel"), ("doux", "douce"), ("léger", "légère"), ("laiteux", "laiteuse")],
        Tone::Vivid => &[("électrique", "électrique"), ("acide", "acide"), ("néon", "néon"), ("sauvage", "sauvage"), ("brûlant", "brûlante"), ("fluo", "fluo")],
        Tone::Muted => &[("vintage", "vintage"), ("fané", "fanée"), ("poussiéreux", "poussiéreuse"), ("feutré", "feutrée"), ("mat", "mate")],
        Tone::Mid => &[("cosmique", "cosmique"), ("hypnotique", "hypnotique"), ("liquide", "liquide"), ("analogique", "analogique"), ("magnétique", "magnétique"), ("fractal", "fractale")],
    }
}

#[derive(PartialEq, Eq, Hash, Debug)]
struct Mood {
    /// Une ou deux familles dominantes (indices dans FAMILIES, ou gris).
    fams: Vec<usize>,
    tone: Tone,
    /// Beaucoup de teintes différentes.
    multi: bool,
}

fn analyse(pal: &[Rgb]) -> Mood {
    let mut weight = [0f32; 10];
    let (mut sum_l, mut sum_c) = (0.0, 0.0);
    for &c in pal {
        let lab = to_oklab(c);
        let chroma = (lab[1] * lab[1] + lab[2] * lab[2]).sqrt();
        sum_l += lab[0];
        sum_c += chroma;
        if chroma < 0.035 {
            weight[if lab[0] < 0.5 { DARK_GRAY } else { LIGHT_GRAY }] += 0.6;
        } else {
            let h = lab[2].atan2(lab[1]).to_degrees().rem_euclid(360.0);
            let f = (0..8)
                .min_by(|&a, &b| {
                    let d = |i: usize| {
                        let x = (h - FAMILIES[i].0).abs();
                        x.min(360.0 - x)
                    };
                    d(a).total_cmp(&d(b))
                })
                .unwrap();
            weight[f] += 1.0 + chroma * 4.0;
        }
    }
    let n = pal.len().max(1) as f32;
    let (l, c) = (sum_l / n, sum_c / n);
    let tone = if l < 0.35 {
        Tone::Dark
    } else if c > 0.15 {
        Tone::Vivid
    } else if l > 0.75 {
        Tone::Light
    } else if c < 0.05 {
        Tone::Muted
    } else {
        Tone::Mid
    };
    let total: f32 = weight.iter().sum();
    let multi = weight[..8].iter().filter(|&&w| w > total * 0.08).count() >= 5;
    let mut order: Vec<usize> = (0..10).filter(|&i| weight[i] > 0.0).collect();
    order.sort_by(|&a, &b| weight[b].total_cmp(&weight[a]));
    let mut fams: Vec<usize> = order.iter().take(1).copied().collect();
    if let (Some(&a), Some(&b)) = (order.first(), order.get(1)) {
        if weight[b] >= weight[a] * 0.25 {
            fams.push(b);
        }
    }
    if fams.is_empty() {
        fams.push(DARK_GRAY);
    }
    Mood { fams, tone, multi }
}

/// Identifiant de l'humeur : le nom automatique ne change que si elle change.
pub fn signature(pal: &[Rgb]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    analyse(pal).hash(&mut h);
    h.finish()
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        // splitmix64
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn pick<T: Copy>(&mut self, v: &[T]) -> T {
        v[(self.next() % v.len() as u64) as usize]
    }
}

fn de(noun: &str) -> String {
    let first = noun.chars().next().unwrap_or('x');
    if "AEIOUYÉÈÊÂÎÔaeiouyéèêâîô".contains(first) {
        format!("d'{noun}")
    } else {
        format!("de {noun}")
    }
}

/// Nom inspiré de la palette. `salt` change le tirage (bouton « Autre nom »).
pub fn generate(pal: &[Rgb], salt: u64) -> String {
    let mood = analyse(pal);
    let mut rng = Rng(signature(pal) ^ salt.wrapping_mul(0xD6E8_FEB8_6659_FD93));
    let main = if mood.multi && rng.next() % 3 != 0 { &MULTI[..] } else { words(mood.fams[0]) };
    let n1 = rng.pick(main);
    let second = mood.fams.get(1).map(|&f| words(f)).filter(|w| !std::ptr::eq(*w, main));
    let n2 = second.map(|w| rng.pick(w)).filter(|n| n.0 != n1.0);
    let adj = rng.pick(adjectives(mood.tone));
    let adj = if n1.1 { adj.1 } else { adj.0 };
    match (n2, rng.next() % 3) {
        (Some(n2), 0) => format!("{} & {}", n1.0, n2.0),
        (Some(n2), 1) => format!("{} {}", n1.0, de(n2.0)),
        _ => format!("{} {}", n1.0, adj),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn red_palette_gets_red_word() {
        let pal = vec![[200, 20, 20], [230, 40, 30], [150, 10, 15]];
        let reds: Vec<&str> = RED.iter().map(|n| n.0).collect();
        for salt in 0..20 {
            let name = generate(&pal, salt);
            assert!(reds.iter().any(|r| name.starts_with(r)), "{name}");
        }
    }

    #[test]
    fn stable_and_varied() {
        let pal = vec![[20, 40, 120], [40, 200, 220], [250, 240, 230]];
        assert_eq!(generate(&pal, 3), generate(&pal, 3));
        let names: std::collections::HashSet<String> = (0..30).map(|s| generate(&pal, s)).collect();
        assert!(names.len() > 5, "{names:?}");
    }

    #[test]
    fn elision_and_agreement() {
        assert_eq!(de("Ambre"), "d'Ambre");
        assert_eq!(de("Écume"), "d'Écume");
        assert_eq!(de("Lagon"), "de Lagon");
        // Palette sombre et bleue : adjectif accordé au masculin des noms bleus.
        let pal = vec![[5, 10, 40], [10, 20, 60], [0, 5, 25]];
        for s in 0..20 {
            let n = generate(&pal, s);
            assert!(!n.contains("profonde") && !n.contains("secrète"), "{n}");
        }
    }

    #[test]
    fn rainbow_is_multi() {
        let pal: Vec<Rgb> = (0..12).map(|i| crate::color::from_hsv(i as f32 * 30.0, 0.9, 0.9)).collect();
        assert!(analyse(&pal).multi);
    }

    #[test]
    #[ignore]
    fn exemples() {
        for p in crate::resolume::list(&crate::resolume::default_dir()) {
            let names: Vec<String> = (0..3).map(|s| generate(&p.colors, s)).collect();
            eprintln!("{:<24} -> {}", p.name, names.join("  |  "));
        }
    }
}