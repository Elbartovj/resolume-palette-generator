//! Langue de l'interface : français, anglais ou portugais.
//! Les noms automatiques de palette restent en français / anglais (voir `naming`).
//!
//! `tr!("fr", "en", "pt")` donne un `&'static str` ;
//! `tr!("fr {}", "en {}", "pt {}"; x)` donne un `String` formaté.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ui {
    Fr,
    En,
    Pt,
}

impl Ui {
    pub const ALL: [Ui; 3] = [Ui::Fr, Ui::En, Ui::Pt];

    /// Nom de la langue dans cette langue (toujours lisible, quelle que soit l'interface).
    pub fn native(self) -> &'static str {
        match self {
            Ui::Fr => "Français",
            Ui::En => "English",
            Ui::Pt => "Português",
        }
    }

    fn code(self) -> &'static str {
        match self {
            Ui::Fr => "fr",
            Ui::En => "en",
            Ui::Pt => "pt",
        }
    }

    fn from_code(s: &str) -> Option<Ui> {
        Ui::ALL.into_iter().find(|u| u.code() == s.trim())
    }
}

static LANG: AtomicU8 = AtomicU8::new(0);

pub fn lang() -> Ui {
    match LANG.load(Ordering::Relaxed) {
        1 => Ui::En,
        2 => Ui::Pt,
        _ => Ui::Fr,
    }
}

fn config_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("resolume-palettes").join("langue.txt"))
}

fn store(l: Ui) {
    LANG.store(l as u8, Ordering::Relaxed);
}

/// Change la langue et la mémorise pour les prochains lancements.
pub fn set(l: Ui) {
    store(l);
    if let Some(p) = config_path() {
        let _ = std::fs::create_dir_all(p.parent().unwrap());
        let _ = std::fs::write(p, l.code());
    }
}

/// Au démarrage : langue mémorisée, sinon celle de Windows (anglais par défaut).
pub fn init() {
    let saved = config_path().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|s| Ui::from_code(&s));
    store(saved.unwrap_or_else(system));
}

#[cfg(windows)]
fn system() -> Ui {
    use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;
    // Langue principale = 10 bits de poids faible du LANGID.
    match unsafe { GetUserDefaultUILanguage() } & 0x3FF {
        0x0C => Ui::Fr,
        0x16 => Ui::Pt,
        _ => Ui::En,
    }
}

#[cfg(not(windows))]
fn system() -> Ui {
    Ui::En
}

macro_rules! tr {
    ($fr:literal, $en:literal, $pt:literal $(,)?) => {
        match $crate::i18n::lang() {
            $crate::i18n::Ui::Fr => $fr,
            $crate::i18n::Ui::En => $en,
            $crate::i18n::Ui::Pt => $pt,
        }
    };
    ($fr:literal, $en:literal, $pt:literal; $($arg:expr),+ $(,)?) => {
        match $crate::i18n::lang() {
            $crate::i18n::Ui::Fr => format!($fr, $($arg),+),
            $crate::i18n::Ui::En => format!($en, $($arg),+),
            $crate::i18n::Ui::Pt => format!($pt, $($arg),+),
        }
    };
}
