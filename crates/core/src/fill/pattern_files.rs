//! Patterns kept as files: a PNG of the tile and a small JSON file with its
//! name, so names keep their capitals and spaces.

use std::io::Cursor;
use std::path::Path;

use image::{ImageFormat, RgbaImage};
use serde::{Deserialize, Serialize};

use super::pattern::Pattern;
use crate::paint::preset::slug;

#[derive(Serialize, Deserialize)]
struct Header {
    name: String,
}

pub fn save(dir: &Path, pattern: &Pattern) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let raw: Vec<u8> = pattern.pixels.iter().flatten().copied().collect();
    let img = RgbaImage::from_raw(pattern.w, pattern.h, raw)
        .ok_or_else(|| std::io::Error::other("the pattern does not match its size"))?;
    let mut png = Cursor::new(Vec::new());
    img.write_to(&mut png, ImageFormat::Png)
        .map_err(std::io::Error::other)?;
    let base = slug(&pattern.name);
    std::fs::write(dir.join(format!("{base}.png")), png.into_inner())?;
    let head = Header {
        name: pattern.name.clone(),
    };
    let text = serde_json::to_string(&head).map_err(std::io::Error::other)?;
    std::fs::write(dir.join(format!("{base}.json")), text)
}

pub fn remove(dir: &Path, name: &str) {
    let base = slug(name);
    for ext in ["png", "json"] {
        let _ = std::fs::remove_file(dir.join(format!("{base}.{ext}")));
    }
}

/// Every saved pattern by name (each with id 0), and a note for each that
/// could not be read.
pub fn load_all(dir: &Path) -> (Vec<Pattern>, Vec<String>) {
    let (mut found, mut notes) = (Vec::new(), Vec::new());
    let Ok(entries) = std::fs::read_dir(dir) else {
        return (found, notes);
    };
    for path in entries.flatten().map(|e| e.path()) {
        if path.extension().is_none_or(|e| e != "json") {
            continue;
        }
        match read(&path) {
            Some(p) => found.push(p),
            None => notes.push(format!("The pattern {} could not be read", path.display())),
        }
    }
    found.sort_by_key(|p| p.name.to_lowercase());
    (found, notes)
}

fn read(json: &Path) -> Option<Pattern> {
    let head: Header = serde_json::from_str(&std::fs::read_to_string(json).ok()?).ok()?;
    let bytes = std::fs::read(json.with_extension("png")).ok()?;
    let img = image::load_from_memory_with_format(&bytes, ImageFormat::Png)
        .ok()?
        .to_rgba8();
    let (w, h) = img.dimensions();
    let pixels = img.pixels().map(|p| p.0).collect();
    Pattern::new(0, &head.name, w, h, pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pattern_comes_back_pixel_for_pixel() {
        let dir = std::env::temp_dir().join(format!("photogon-pat-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let px = vec![
            [1, 2, 3, 255],
            [4, 5, 6, 128],
            [7, 8, 9, 0],
            [250, 251, 252, 255],
        ];
        let p = Pattern::new(7, "Weave & Co", 2, 2, px.clone()).unwrap();
        save(&dir, &p).unwrap();
        std::fs::write(dir.join("junk.json"), "{}").unwrap();
        let (found, notes) = load_all(&dir);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].name.as_str(), found[0].id), ("Weave & Co", 0));
        assert_eq!(*found[0].pixels, px);
        assert_eq!(notes.len(), 1);
        remove(&dir, "Weave & Co");
        assert!(load_all(&dir).0.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
