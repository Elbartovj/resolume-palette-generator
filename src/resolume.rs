//! Lecture / écriture des palettes de Resolume (Presets\Color Palettes\*.xml).
//!
//! Chaque couleur est un `<Choice name="0xRRGGBBAA 2" value="…"/>` où `value`
//! est le même entier 32 bits lu en petit-boutiste : 0xAABBGGRR en décimal.

use crate::color::{Rgb, Rgba};
use std::path::{Path, PathBuf};

pub struct PaletteFile {
    pub name: String,
    pub path: PathBuf,
    pub colors: Vec<Rgb>,
    /// Opacité de chaque couleur (même longueur que `colors`).
    pub alphas: Vec<u8>,
}

impl PaletteFile {
    pub fn rgba(&self) -> Vec<Rgba> {
        self.colors.iter().zip(&self.alphas).map(|(c, &a)| [c[0], c[1], c[2], a]).collect()
    }
}

/// Dossier des palettes de Resolume Arena (ou d'Avenue).
pub fn default_dir() -> PathBuf {
    let home = std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default();
    let candidates = [
        home.join("Documents"),
        home.join("OneDrive").join("Documents"),
        home.join("OneDrive").join("Documents"),
    ];
    for docs in &candidates {
        for app in ["Resolume Arena", "Resolume Avenue"] {
            let d = docs.join(app).join("Presets").join("Color Palettes");
            if d.is_dir() {
                return d;
            }
        }
    }
    candidates[0].join("Resolume Arena").join("Presets").join("Color Palettes")
}

pub fn value_of(c: Rgba) -> u32 {
    u32::from_le_bytes(c)
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(" {name}=\"");
    let i = tag.find(&key)? + key.len();
    let j = tag[i..].find('"')?;
    Some(&tag[i..i + j])
}

pub fn parse(xml: &str) -> Option<(String, Vec<Rgba>)> {
    if !xml.contains("ColorPalette") {
        return None;
    }
    let name = xml
        .find("<Preset")
        .and_then(|i| attr(&xml[i..], "name"))
        .map(unescape)
        .unwrap_or_default();
    let mut colors = Vec::new();
    let mut rest = xml;
    while let Some(i) = rest.find("<Choice") {
        rest = &rest[i + 7..];
        let end = rest.find("/>").unwrap_or(rest.len());
        let tag = &rest[..end];
        // Couleur lue dans `value` (fiable), sinon dans le nom « 0xRRGGBBAA ».
        let c = attr(tag, "value")
            .and_then(|v| v.parse::<u64>().ok())
            .map(|v| (v as u32).to_le_bytes())
            .or_else(|| attr(tag, "name").and_then(|n| crate::color::parse_hex_rgba(n.split(' ').next().unwrap_or(n))));
        if let Some(c) = c {
            colors.push(c);
        }
    }
    Some((name, colors))
}

pub fn read(path: &Path) -> Option<PaletteFile> {
    let xml = std::fs::read_to_string(path).ok()?;
    let (mut name, cols) = parse(&xml)?;
    if name.is_empty() {
        name = path.file_stem()?.to_string_lossy().into_owned();
    }
    let colors = cols.iter().map(|&c| crate::color::rgb(c)).collect();
    let alphas = cols.iter().map(|c| c[3]).collect();
    Some(PaletteFile { name, path: path.to_path_buf(), colors, alphas })
}

pub fn list(dir: &Path) -> Vec<PaletteFile> {
    let mut v: Vec<PaletteFile> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("xml")))
        .filter_map(|p| read(&p))
        .collect();
    v.sort_by_key(|p| p.name.to_lowercase());
    v
}

pub fn to_xml(name: &str, colors: &[Rgba]) -> String {
    let first = colors.first().copied().unwrap_or([255, 0, 0, 255]);
    let mut s = String::new();
    s.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\n");
    s.push_str(&format!(
        "<Preset name=\"{}\" uniqueId=\"PARAM_SPACE_COLOR_PALETTE\"\n        className=\"ColorPalette\">\n",
        escape(name)
    ));
    s.push_str("  <versionInfo name=\"Resolume Arena\" majorVersion=\"7\" minorVersion=\"3\" microVersion=\"0\"\n               revision=\"70000\"/>\n");
    s.push_str("  <ColorPalette name=\"ColorPalette\">\n    <Params name=\"Params\">\n");
    s.push_str(&format!(
        "      <ParamChoice name=\"Colors\" default=\"4278190335\" value=\"{}\" storeChoices=\"1\">\n",
        value_of(first)
    ));
    for c in colors {
        s.push_str(&format!(
            "        <Choice name=\"0x{:02x}{:02x}{:02x}{:02x} 2\" value=\"{}\" enabled=\"1\" active=\"1\"\n                shortName=\"\"/>\n",
            c[0],
            c[1],
            c[2],
            c[3],
            value_of(*c)
        ));
    }
    s.push_str("      </ParamChoice>\n    </Params>\n  </ColorPalette>\n</Preset>\n");
    s
}

/// Nom de fichier sûr pour Windows.
pub fn file_name(name: &str) -> String {
    let mut s: String = name
        .chars()
        .map(|c| if "<>:\"/\\|?*".contains(c) || c.is_control() { '_' } else { c })
        .collect();
    s = s.trim().trim_end_matches('.').to_string();
    if s.is_empty() {
        s = tr!("Sans titre", "Untitled", "Sem título").into();
    }
    format!("{s}.xml")
}

pub fn write(path: &Path, name: &str, colors: &[Rgba]) -> std::io::Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    std::fs::write(path, to_xml(name, colors))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn value_matches_resolume() {
        // Exemple tiré de « Broadway Boogie Woogie.xml ».
        assert_eq!(value_of([0x31, 0x42, 0x90, 255]), 4287644209);
        assert_eq!(value_of([0xf0, 0xd3, 0x2d, 255]), 4281193456);
    }

    #[test]
    fn roundtrip() {
        let cols = vec![[1, 2, 3, 255], [250, 128, 7, 128], [0, 0, 0, 0]];
        let xml = to_xml("Test & co", &cols);
        assert!(xml.contains("name=\"0xfa800780 2\""));
        let (n, c) = parse(&xml).unwrap();
        assert_eq!(n, "Test & co");
        assert_eq!(c, cols);
    }

    #[test]
    fn reads_shipped_palettes() {
        let d = default_dir();
        if d.is_dir() {
            for p in list(&d) {
                assert!(!p.colors.is_empty(), "{}", p.name);
            }
        }
    }
}
