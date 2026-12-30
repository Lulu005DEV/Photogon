//! Brush presets kept as files: a JSON file for the settings and a PNG for
//! each picture the brush uses.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::{BrushImages, BrushSettings, Mask, Mixing};

#[derive(Clone, Debug)]
pub struct BrushPreset {
    pub name: String,
    /// The folder it is listed under in the Brushes panel.
    pub folder: String,
    pub settings: BrushSettings,
    pub images: BrushImages,
    /// The mixture of a brush kept with the Mixer Brush.
    pub mixing: Option<Mixing>,
}

#[derive(Serialize, Deserialize)]
struct Header {
    name: String,
    #[serde(default)]
    folder: String,
    settings: BrushSettings,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mixing: Option<Mixing>,
    tip: bool,
    texture: bool,
    dual: bool,
}

/// A file-safe version of a name.
pub fn slug(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let s = s.trim_matches('-').to_owned();
    if s.is_empty() {
        "brush".to_owned()
    } else {
        s.chars().take(60).collect()
    }
}

fn side(dir: &Path, slug: &str, part: &str) -> PathBuf {
    dir.join(format!("{slug}.{part}.png"))
}

/// Writes a preset, replacing one of the same name.
pub fn save(dir: &Path, preset: &BrushPreset) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let slug = slug(&preset.name);
    let parts = [
        ("tip", &preset.images.tip),
        ("texture", &preset.images.texture),
        ("dual", &preset.images.dual),
    ];
    for (part, mask) in parts {
        let file = side(dir, &slug, part);
        match mask.as_deref().and_then(Mask::to_png) {
            Some(png) => std::fs::write(file, png)?,
            None => {
                let _ = std::fs::remove_file(file);
            }
        }
    }
    let header = Header {
        name: preset.name.clone(),
        folder: preset.folder.clone(),
        settings: preset.settings,
        mixing: preset.mixing,
        tip: preset.images.tip.is_some(),
        texture: preset.images.texture.is_some(),
        dual: preset.images.dual.is_some(),
    };
    let text = serde_json::to_string_pretty(&header).map_err(std::io::Error::other)?;
    std::fs::write(dir.join(format!("{slug}.json")), text)
}

pub fn remove(dir: &Path, name: &str) {
    let slug = slug(name);
    let _ = std::fs::remove_file(dir.join(format!("{slug}.json")));
    for part in ["tip", "texture", "dual"] {
        let _ = std::fs::remove_file(side(dir, &slug, part));
    }
}

/// Every preset in the folder, by name, and a note for each file that could
/// not be read.
pub fn load_all(dir: &Path) -> (Vec<BrushPreset>, Vec<String>) {
    let mut found = Vec::new();
    let mut notes = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return (found, notes);
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "json") {
            continue;
        }
        match read(dir, &path) {
            Some(p) => found.push(p),
            None => notes.push(format!(
                "The brush file {} could not be read",
                path.display()
            )),
        }
    }
    found.sort_by_key(|p| p.name.to_lowercase());
    (found, notes)
}

fn read(dir: &Path, path: &Path) -> Option<BrushPreset> {
    let header: Header = serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
    let slug = path.file_stem()?.to_str()?.to_owned();
    let picture = |wanted: bool, part: &str| -> Option<Option<Arc<Mask>>> {
        if !wanted {
            return Some(None);
        }
        let bytes = std::fs::read(side(dir, &slug, part)).ok()?;
        Some(Some(Arc::new(Mask::from_png(&bytes)?)))
    };
    Some(BrushPreset {
        name: header.name,
        folder: header.folder,
        settings: header.settings,
        images: BrushImages {
            tip: picture(header.tip, "tip")?,
            texture: picture(header.texture, "texture")?,
            dual: picture(header.dual, "dual")?,
        },
        mixing: header.mixing,
    })
}
