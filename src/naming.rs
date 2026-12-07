//! Noms de palette aléatoires inspirés des couleurs : familles de teintes
//! dominantes + humeur (sombre, claire, vive, terne…), en français, en
//! anglais ou mélangé. Les listes sont dans des chaînes compactes :
//! « Nom/f » = féminin, « _ » = espace ; adjectifs « masculin|féminin ».

use crate::color::{to_oklab, Rgb};
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Fr,
    En,
    Mix,
}

impl Lang {
    pub const ALL: [Lang; 3] = [Lang::Mix, Lang::Fr, Lang::En];
    pub fn label(self) -> &'static str {
        match self {
            Lang::Fr => tr!("Français", "French", "Francês"),
            Lang::En => tr!("Anglais", "English", "Inglês"),
            Lang::Mix => tr!("Mélangé", "Mixed", "Misto"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Tone {
    Dark,
    Light,
    Vivid,
    Muted,
    Mid,
}

const TONES: [Tone; 5] = [Tone::Dark, Tone::Light, Tone::Vivid, Tone::Muted, Tone::Mid];

// --------------------------------------------------------------------------- mots

/// Familles : centre de teinte OKLab (degrés), noms FR, noms EN.
/// Ordre : 8 familles chromatiques, puis gris sombre, gris clair, multicolore.
const FAMILIES: [(f32, &str, &str); 11] = [
    (25.0,
     "Braise/f Cerise/f Volcan Rubis Grenade/f Coquelicot Incendie Cardinal Carmin Piment Lave/f Corail Brasier Fraise/f Griotte/f Hibiscus Tison Écarlate/f Bordeaux Feu",
     "Ember Cherry Volcano Ruby Pomegranate Poppy Wildfire Cardinal Carmine Chili Lava Coral Inferno Strawberry Cinnabar Hibiscus Scarlet Crimson Blaze Furnace"),
    (60.0,
     "Ambre Crépuscule Mandarine/f Rouille/f Cuivre Safran Abricot Papaye/f Kumquat Terracotta/f Mangue/f Clémentine/f Paprika Bronze Cannelle/f Potiron Caramel Renard Sienne/f Aurore/f",
     "Amber Dusk Tangerine Rust Copper Saffron Apricot Papaya Sunset Terracotta Mango Clementine Paprika Bronze Cinnamon Pumpkin Caramel Fox Marmalade Tiger"),
    (100.0,
     "Soleil Citron Miel Or Tournesol Moutarde/f Mimosa Banane/f Canari Curcuma Vanille/f Blé Zeste Ananas Topaze/f Éclair Laiton Pollen Paille/f Midi",
     "Sun Lemon Honey Gold Sunflower Mustard Mimosa Banana Canary Turmeric Vanilla Wheat Zest Pineapple Topaz Lightning Brass Pollen Daffodil Noon"),
    (140.0,
     "Jungle/f Menthe/f Mousse/f Jade Absinthe/f Forêt/f Lichen Émeraude/f Fougère/f Pistache/f Olive/f Bambou Cactus Kiwi Sauge/f Lierre Basilic Chlorophylle/f Amazonie/f Matcha",
     "Jungle Mint Moss Jade Absinthe Forest Lichen Emerald Fern Pistachio Olive Bamboo Cactus Kiwi Sage Ivy Basil Chlorophyll Lime Matcha"),
    (200.0,
     "Lagon Glacier Turquoise/f Écume/f Lagune/f Embrun Atoll Récif Banquise/f Piscine/f Givre Cristal Marée/f Ondine/f Aigue-marine/f Méduse/f Cascade/f Riviera/f Iceberg Sirène/f",
     "Lagoon Glacier Turquoise Seafoam Atoll Reef Ice Pool Frost Crystal Tide Mermaid Aquamarine Jellyfish Cascade Riviera Iceberg Spray Caribbean Surf"),
    (255.0,
     "Océan Abysse Saphir Cobalt Orage Minuit Indigo Azur Lapis Marine/f Galaxie/f Comète/f Nébuleuse/f Tempête/f Horizon Pétrole Denim Myrtille/f Atlantide/f Zénith",
     "Ocean Abyss Sapphire Cobalt Storm Midnight Indigo Azure Lapis Navy Galaxy Comet Nebula Tempest Horizon Denim Blueberry Atlantis Zenith Deep"),
    (305.0,
     "Améthyste/f Lavande/f Orchidée/f Aubergine/f Prune/f Violette/f Iris Lilas Cassis Mûre/f Glycine/f Bruyère/f Mauve/f Pourpre/f Raisin Figue/f Encens Velours Ultraviolet Opale/f",
     "Amethyst Lavender Orchid Plum Violet Iris Lilac Blackcurrant Wisteria Heather Mauve Grape Fig Incense Velvet Ultraviolet Opal Twilight Eggplant Potion"),
    (345.0,
     "Flamant Bonbon Pivoine/f Fuchsia Framboise/f Magnolia Rose/f Barbe-à-papa/f Chewing-gum Litchi Pétale Grenadine/f Dragée/f Guimauve/f Corolle/f Sakura Pastèque/f Flamenco Tutu Bégonia",
     "Flamingo Candy Peony Fuchsia Raspberry Magnolia Rose Cotton_Candy Bubblegum Lychee Petal Grenadine Marshmallow Blossom Sakura Watermelon Flamenco Tutu Begonia Sorbet"),
    (0.0,
     "Ombre/f Charbon Encre/f Nuit/f Onyx Fumée/f Graphite Ardoise/f Obsidienne/f Asphalte Suie/f Basalte Corbeau Éclipse/f Néant Goudron Silence Tunnel Crypte/f Abîme",
     "Shadow Coal Ink Night Onyx Smoke Graphite Slate Obsidian Asphalt Soot Basalt Raven Eclipse Void Tar Silence Tunnel Crypt Static"),
    (0.0,
     "Brume/f Neige/f Nacre/f Ivoire Perle/f Béton Coton Craie/f Plume/f Nuage Porcelaine/f Albâtre Lin Sel Argent Écho Cendre/f Marbre Fantôme Satin",
     "Mist Snow Pearl Ivory Concrete Cotton Chalk Feather Cloud Porcelain Alabaster Linen Salt Silver Echo Ash Marble Ghost Satin Fog"),
    (0.0,
     "Prisme Kaléidoscope Arc-en-ciel Carnaval Spectre Mirage Hologramme Aurore_boréale/f Festival Confettis Disco Rave/f Chimère/f Fête_foraine/f Vitrail Paon Feu_d'artifice Mosaïque/f Psyché/f Fiesta/f",
     "Prism Kaleidoscope Rainbow Carnival Spectrum Mirage Hologram Aurora Festival Confetti Disco Rave Chimera Funfair Stained_Glass Peacock Fireworks Mosaic Psychedelia Fiesta"),
];
const DARK_GRAY: usize = 8;
const LIGHT_GRAY: usize = 9;
const MULTI: usize = 10;

/// Adjectifs par humeur (ordre de TONES) : FR « m|f », EN.
const ADJ: [(&str, &str); 5] = [
    ("nocturne profond|profonde sombre secret|secrète lunaire souterrain|souterraine occulte silencieux|silencieuse interdit|interdite abyssal|abyssale obscur|obscure mystique gothique noir|noire clandestin|clandestine",
     "Nocturnal Deep Dark Secret Lunar Underground Occult Silent Forbidden Abyssal Obscure Mystic Gothic Black Midnight"),
    ("aérien|aérienne pastel doux|douce léger|légère laiteux|laiteuse poudré|poudrée sucré|sucrée givré|givrée céleste vaporeux|vaporeuse tendre lumineux|lumineuse matinal|matinale cotonneux|cotonneuse angélique",
     "Airy Pastel Soft Light Milky Powder Sugar Frosted Celestial Dreamy Tender Bright Morning Cloudy Angelic"),
    ("électrique acide néon sauvage brûlant|brûlante fluo explosif|explosive radioactif|radioactive survolté|survoltée toxique intense hurlant|hurlante frénétique tropical|tropicale atomique",
     "Electric Acid Neon Wild Burning Fluo Explosive Radioactive Hyper Toxic Intense Screaming Frantic Tropical Atomic"),
    ("vintage fané|fanée poussiéreux|poussiéreuse feutré|feutrée mat|mate délavé|délavée nostalgique rétro oublié|oubliée ancien|ancienne patiné|patinée sépia mélancolique usé|usée brumeux|brumeuse",
     "Vintage Faded Dusty Muted Matte Washed Nostalgic Retro Forgotten Ancient Weathered Sepia Melancholy Worn Hazy"),
    ("cosmique hypnotique liquide analogique magnétique fractal|fractale synthétique onirique digital|digitale orbital|orbitale modulaire sidéral|sidérale cinématique pulsé|pulsée quantique",
     "Cosmic Hypnotic Liquid Analog Magnetic Fractal Synthetic Dreamlike Digital Orbital Modular Sidereal Cinematic Pulsing Quantum"),
];

/// Cadres : « ~ » = « de Nom » (avec élision), « @ » = Nom tel quel.
const FRAMES_FR: &str = "Rêve_~ Souvenir_~ Les_Nuits_~ Écho_~ Ballade_~ Fragments_~ Mémoires_~ Parfum_~ Éclat_~ Odyssée_~ L'Heure_~ Le_Temps_~ Opération_@ Projet_@ Club_@ Station_@ Mission_@ Code_@ Protocole_@ Secteur_@";
const FRAMES_EN: &str = "@_Dreams Dreams_of_@ Echoes_of_@ Nights_of_@ Operation_@ Project_@ Club_@ Station_@ @_Protocol @_Fever @_Rain @_Paradise @_Overdrive Code_@ The_@_Sessions @_Club Return_of_@ @_Motel Planet_@ @_Highway";
const NUMBERS: [&str; 18] = ["77", "303", "808", "909", "2000", "3000", "64", "99", "1984", "4", "7", "13", "42", "101", "9000", "2049", "88", "X"];

#[derive(Clone, Copy, PartialEq, Debug)]
struct Noun {
    word: &'static str,
    fem: bool,
}

struct Words {
    fr: Vec<Vec<Noun>>,
    en: Vec<Vec<&'static str>>,
    adj_fr: Vec<Vec<(&'static str, &'static str)>>,
    adj_en: Vec<Vec<&'static str>>,
    frames_fr: Vec<&'static str>,
    frames_en: Vec<&'static str>,
}

static WORDS: LazyLock<Words> = LazyLock::new(|| Words {
    fr: FAMILIES
        .iter()
        .map(|f| {
            f.1.split_whitespace()
                .map(|w| match w.strip_suffix("/f") {
                    Some(x) => Noun { word: x, fem: true },
                    None => Noun { word: w, fem: false },
                })
                .collect()
        })
        .collect(),
    en: FAMILIES.iter().map(|f| f.2.split_whitespace().collect()).collect(),
    adj_fr: ADJ
        .iter()
        .map(|a| a.0.split_whitespace().map(|w| w.split_once('|').unwrap_or((w, w))).collect())
        .collect(),
    adj_en: ADJ.iter().map(|a| a.1.split_whitespace().collect()).collect(),
    frames_fr: FRAMES_FR.split_whitespace().collect(),
    frames_en: FRAMES_EN.split_whitespace().collect(),
});

fn sp(s: &str) -> String {
    s.replace('_', " ")
}

// --------------------------------------------------------------------------- analyse

#[derive(PartialEq, Eq, Hash, Debug)]
struct Mood {
    /// Une ou deux familles dominantes.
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
            let d = |i: usize| {
                let x = (h - FAMILIES[i].0).abs();
                x.min(360.0 - x)
            };
            let f = (0..8).min_by(|&a, &b| d(a).total_cmp(&d(b))).unwrap();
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

// --------------------------------------------------------------------------- tirage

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
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    fn pick<T: Copy>(&mut self, v: &[T]) -> T {
        v[self.below(v.len())]
    }
}

fn de(noun: &str) -> String {
    let first = noun.chars().next().unwrap_or('x');
    if "AEIOUYHÉÈÊÂÎÔaeiouyhéèêâîô".contains(first) {
        format!("d'{noun}")
    } else {
        format!("de {noun}")
    }
}

fn agree(n: Noun, adj: (&str, &str)) -> String {
    format!("{} {}", sp(n.word), if n.fem { adj.1 } else { adj.0 })
}

/// Modèles, avec leur poids : adjectif, « & », « de » / composé, cadre, numéro, adjectif + numéro.
const PATTERN_WEIGHTS: [u64; 6] = [30, 12, 18, 25, 10, 5];

fn pattern(rng: &mut Rng) -> usize {
    let total: u64 = PATTERN_WEIGHTS.iter().sum();
    let mut r = rng.next() % total;
    for (i, &w) in PATTERN_WEIGHTS.iter().enumerate() {
        if r < w {
            return i;
        }
        r -= w;
    }
    0
}

/// Familles des deux mots : la principale (parfois « multicolore ») et la seconde
/// (sinon un autre mot de la même famille).
fn families(mood: &Mood, rng: &mut Rng) -> (usize, usize) {
    let main = if mood.multi && rng.below(3) != 0 { MULTI } else { mood.fams[0] };
    let second = mood.fams.get(1).copied().filter(|&f| f != main).unwrap_or(mood.fams[0]);
    (main, second)
}

fn tone_index(t: Tone) -> usize {
    TONES.iter().position(|&x| x == t).unwrap()
}

fn generate_fr(mood: &Mood, rng: &mut Rng) -> String {
    let w = &*WORDS;
    let (f1, f2) = families(mood, rng);
    let n1 = rng.pick(&w.fr[f1]);
    let mut n2 = rng.pick(&w.fr[f2]);
    if n2.word == n1.word {
        n2 = w.fr[f2][(w.fr[f2].iter().position(|x| x.word == n1.word).unwrap() + 1) % w.fr[f2].len()];
    }
    let adj = rng.pick(&w.adj_fr[tone_index(mood.tone)]);
    match pattern(rng) {
        1 => format!("{} & {}", sp(n1.word), sp(n2.word)),
        2 => format!("{} {}", sp(n1.word), sp(&de(n2.word))),
        3 => {
            let frame = sp(rng.pick(&w.frames_fr));
            frame.replace('~', &sp(&de(n1.word))).replace('@', &sp(n1.word))
        }
        4 => format!("{} {}", sp(n1.word), rng.pick(&NUMBERS)),
        5 => format!("{} {}", agree(n1, adj), rng.pick(&NUMBERS)),
        _ => agree(n1, adj),
    }
}

fn generate_en(mood: &Mood, rng: &mut Rng) -> String {
    let w = &*WORDS;
    let (f1, f2) = families(mood, rng);
    let n1 = rng.pick(&w.en[f1]);
    let mut n2 = rng.pick(&w.en[f2]);
    if n2 == n1 {
        n2 = w.en[f2][(w.en[f2].iter().position(|x| *x == n1).unwrap() + 1) % w.en[f2].len()];
    }
    let adj = rng.pick(&w.adj_en[tone_index(mood.tone)]);
    match pattern(rng) {
        1 => format!("{} & {}", sp(n1), sp(n2)),
        2 => format!("{} {}", sp(n2), sp(n1)),
        3 => sp(&rng.pick(&w.frames_en).replace('@', n1)),
        4 => format!("{} {}", sp(n1), rng.pick(&NUMBERS)),
        5 => format!("{} {} {}", adj, sp(n1), rng.pick(&NUMBERS)),
        _ => format!("{} {}", adj, sp(n1)),
    }
}

/// Nom inspiré de la palette. `salt` change le tirage (bouton « Autre nom »).
pub fn generate(pal: &[Rgb], salt: u64, lang: Lang) -> String {
    let mood = analyse(pal);
    let mut rng = Rng(signature(pal) ^ salt.wrapping_mul(0xD6E8_FEB8_6659_FD93));
    let fr = match lang {
        Lang::Fr => true,
        Lang::En => false,
        Lang::Mix => rng.below(2) == 0,
    };
    if fr {
        generate_fr(&mood, &mut rng)
    } else {
        generate_en(&mood, &mut rng)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_are_well_formed() {
        let w = &*WORDS;
        for f in 0..11 {
            assert_eq!(w.fr[f].len(), 20, "FR famille {f}");
            assert_eq!(w.en[f].len(), 20, "EN famille {f}");
        }
        for t in 0..5 {
            assert_eq!(w.adj_fr[t].len(), 15, "adjectifs FR {t}");
            assert_eq!(w.adj_en[t].len(), 15, "adjectifs EN {t}");
        }
        assert_eq!(w.frames_fr.len(), 20);
        assert_eq!(w.frames_en.len(), 20);
    }

    #[test]
    fn red_palette_gets_red_word() {
        let pal = vec![[200, 20, 20], [230, 40, 30], [150, 10, 15]];
        let w = &*WORDS;
        for lang in [Lang::Fr, Lang::En] {
            for salt in 0..40 {
                let name = generate(&pal, salt, lang);
                let ok = w.fr[0].iter().any(|n| name.contains(&sp(n.word))) || w.en[0].iter().any(|n| name.contains(&sp(n)));
                assert!(ok, "{name}");
            }
        }
    }

    #[test]
    fn many_different_names() {
        let pal = vec![[20, 40, 120], [40, 200, 220], [250, 240, 230]];
        assert_eq!(generate(&pal, 3, Lang::Mix), generate(&pal, 3, Lang::Mix));
        let names: std::collections::HashSet<String> = (0..500).map(|s| generate(&pal, s, Lang::Mix)).collect();
        assert!(names.len() > 450, "seulement {} noms différents sur 500", names.len());
    }

    #[test]
    fn elision_and_agreement() {
        assert_eq!(de("Ambre"), "d'Ambre");
        assert_eq!(de("Écume"), "d'Écume");
        assert_eq!(de("Hibiscus"), "d'Hibiscus");
        assert_eq!(de("Lagon"), "de Lagon");
        assert_eq!(agree(Noun { word: "Lave", fem: true }, ("profond", "profonde")), "Lave profonde");
        assert_eq!(agree(Noun { word: "Volcan", fem: false }, ("profond", "profonde")), "Volcan profond");
        for s in 0..300 {
            let n = generate(&[[200, 30, 30]], s, Lang::Fr);
            assert!(!n.contains('_') && !n.contains('~') && !n.contains('@'), "{n}");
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
            let names: Vec<String> = (0..4).map(|s| generate(&p.colors, s, Lang::Mix)).collect();
            eprintln!("{:<24} -> {}", p.name, names.join("  |  "));
        }
    }
}
