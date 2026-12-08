//! Vérification des mises à jour : on demande à GitHub la dernière release publiée
//! et on la compare à la version de l'appli (celle de Cargo.toml).
//!
//! Rien n'est envoyé sur l'utilisateur : une simple requête GET vers l'API publique de GitHub.
//! Sans réseau, la vérification échoue en silence (au démarrage) ou l'indique (vérification manuelle).

use std::path::PathBuf;
use std::time::Duration;

/// Dépôt GitHub où sont publiées les releases (exe Windows).
pub const REPO: &str = "Elbartovj/resolume-palette-generator";

/// Version de cette build. `RP_FAKE_VERSION` permet de simuler une vieille version (test).
pub fn current() -> String {
    std::env::var("RP_FAKE_VERSION").unwrap_or_else(|_| env!("CARGO_PKG_VERSION").to_string())
}

pub fn releases_page() -> String {
    format!("https://github.com/{REPO}/releases")
}

#[derive(Clone, Debug)]
pub struct Release {
    /// Version sans le « v » du tag (ex. « 0.6.0 »).
    pub version: String,
    /// Page de la release sur GitHub.
    pub url: String,
    /// Texte de la release (nouveautés), en Markdown.
    pub notes: String,
}

/// Résultat d'une vérification : `Ok(Some)` = plus récente que la nôtre, `Ok(None)` = à jour.
pub type Outcome = Result<Option<Release>, String>;

/// Interroge GitHub (bloquant : à appeler dans un fil à part).
pub fn check() -> Outcome {
    let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(10)).build();
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let resp = agent
        .get(&url)
        .set("User-Agent", concat!("resolume-palette-generator/", env!("CARGO_PKG_VERSION")))
        .set("Accept", "application/vnd.github+json")
        .call();
    let body = match resp {
        Ok(r) => r.into_string().map_err(|e| e.to_string())?,
        // Aucune release publiée pour l'instant.
        Err(ureq::Error::Status(404, _)) => return Ok(None),
        Err(ureq::Error::Status(code, _)) => return Err(format!("GitHub HTTP {code}")),
        Err(e) => return Err(e.to_string()),
    };
    let rel = parse(&body).ok_or_else(|| "réponse GitHub illisible".to_string())?;
    Ok(is_newer(&rel.version, &current()).then_some(rel))
}

/// Lit les champs utiles de la réponse JSON de GitHub.
pub fn parse(json: &str) -> Option<Release> {
    let tag = json_str(json, "tag_name")?;
    let version = tag.trim().trim_start_matches(['v', 'V']).to_string();
    // Construite depuis le tag : la réponse contient d'autres « html_url » (auteur, fichiers).
    let url = format!("https://github.com/{REPO}/releases/tag/{}", tag.trim());
    let notes = json_str(json, "body").unwrap_or_default();
    Some(Release { version, url, notes })
}

/// Valeur texte d'une clé de premier niveau (lecteur JSON minimal, suffisant ici).
fn json_str(json: &str, key: &str) -> Option<String> {
    let pat = format!("\"{key}\"");
    let mut from = 0;
    while let Some(i) = json[from..].find(&pat) {
        let after = from + i + pat.len();
        let rest = json[after..].trim_start();
        if let Some(rest) = rest.strip_prefix(':') {
            let rest = rest.trim_start();
            return rest.strip_prefix('"').and_then(read_string);
        }
        from = after;
    }
    None
}

/// Lit une chaîne JSON (après le guillemet ouvrant) jusqu'au guillemet fermant.
fn read_string(s: &str) -> Option<String> {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                'r' => {}
                't' => out.push('\t'),
                'b' | 'f' => {}
                'u' => {
                    let hex: String = chars.by_ref().take(4).collect();
                    let mut cp = u32::from_str_radix(&hex, 16).ok()?;
                    // Paire de substitution (emoji…).
                    if (0xD800..0xDC00).contains(&cp) {
                        let rest = chars.as_str();
                        if let Some(lo) = rest.strip_prefix("\\u").and_then(|r| r.get(..4)).and_then(|h| u32::from_str_radix(h, 16).ok()) {
                            cp = 0x10000 + ((cp - 0xD800) << 10) + (lo.wrapping_sub(0xDC00) & 0x3FF);
                            chars = rest[6..].chars();
                        }
                    }
                    out.push(char::from_u32(cp).unwrap_or('\u{FFFD}'));
                }
                o => out.push(o),
            },
            c => out.push(c),
        }
    }
    None
}

fn parts(v: &str) -> Vec<u64> {
    let v = v.trim().trim_start_matches(['v', 'V']);
    let v = v.split(['-', '+']).next().unwrap_or(v);
    v.split('.').map(|p| p.trim().parse().unwrap_or(0)).collect()
}

/// `a` est-elle strictement plus récente que `b` ? (« 0.10.0 » > « 0.9.3 »)
pub fn is_newer(a: &str, b: &str) -> bool {
    let (x, y) = (parts(a), parts(b));
    for i in 0..x.len().max(y.len()) {
        let (p, q) = (x.get(i).copied().unwrap_or(0), y.get(i).copied().unwrap_or(0));
        if p != q {
            return p > q;
        }
    }
    false
}

// ------------------------------------------------------------ réglages mémorisés

/// Préférences : vérifier au démarrage, et version que l'utilisateur a choisi d'ignorer.
#[derive(Clone, Debug)]
pub struct Prefs {
    pub auto: bool,
    pub ignored: String,
}

fn prefs_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("resolume-palettes").join("maj.txt"))
}

impl Prefs {
    pub fn load() -> Prefs {
        let mut p = Prefs { auto: true, ignored: String::new() };
        if let Some(s) = prefs_path().and_then(|f| std::fs::read_to_string(f).ok()) {
            for line in s.lines() {
                if let Some((k, v)) = line.split_once('=') {
                    match k.trim() {
                        "auto" => p.auto = v.trim() != "0",
                        "ignorer" => p.ignored = v.trim().to_string(),
                        _ => {}
                    }
                }
            }
        }
        p
    }

    pub fn save(&self) {
        if let Some(f) = prefs_path() {
            let _ = std::fs::create_dir_all(f.parent().unwrap());
            let _ = std::fs::write(f, format!("auto={}\nignorer={}\n", u8::from(self.auto), self.ignored));
        }
    }
}

/// Ouvre une adresse web dans le navigateur par défaut.
pub fn open_url(url: &str) {
    let _ = std::process::Command::new("explorer").arg(url).spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(is_newer("0.6.0", "0.5.0"));
        assert!(is_newer("v0.10.0", "0.9.3"));
        assert!(is_newer("1.0", "0.99.99"));
        assert!(!is_newer("0.5.0", "0.5.0"));
        assert!(!is_newer("0.5", "0.5.0"));
        assert!(!is_newer("0.4.9", "0.5.0"));
        assert!(!is_newer("0.5.0-beta", "0.5.0"));
    }

    #[test]
    fn parses_github_json() {
        let j = r#"{"url":"x","html_url":"https://github.com/a/b/releases/tag/v0.6.0","id":1,
            "tag_name": "v0.6.0","name":"0.6.0","body":"- Alpha par couleur\n- \"Nouveautés\" 🎨",
            "assets":[{"name":"r.exe","html_url":"y"}]}"#;
        let r = parse(j).unwrap();
        assert_eq!(r.version, "0.6.0");
        assert_eq!(r.url, format!("https://github.com/{REPO}/releases/tag/v0.6.0"));
        assert_eq!(r.notes, "- Alpha par couleur\n- \"Nouveautés\" 🎨");
    }
}
