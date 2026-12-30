//! Looks saved by name, each in its own small file.

use std::path::{Path, PathBuf};

use super::presets::over;
use super::settings::Develop;
use crate::io::{IoError, write_atomic};

fn file(dir: &Path, name: &str) -> PathBuf {
    let plain = |c: char| {
        if c.is_alphanumeric() || " -_".contains(c) {
            c
        } else {
            '_'
        }
    };
    let name: String = name.chars().map(plain).collect();
    dir.join(format!("{}.json", name.trim()))
}

/// Saves a look under a name of the user's.
pub fn save(dir: &Path, name: &str, d: &Develop) -> Result<(), IoError> {
    let look = over(d, &Develop::default());
    let text = serde_json::to_string(&look).map_err(|e| IoError::Unsupported(e.to_string()))?;
    std::fs::create_dir_all(dir)?;
    write_atomic(&file(dir, name), text.as_bytes())
}

/// The saved looks, by name.
pub fn saved(dir: &Path) -> Vec<(String, Develop)> {
    let files = std::fs::read_dir(dir).into_iter().flatten().flatten();
    let mut out: Vec<(String, Develop)> = files
        .filter(|f| f.path().extension().is_some_and(|e| e == "json"))
        .filter_map(|f| {
            let text = std::fs::read_to_string(f.path()).ok()?;
            let name = f.path().file_stem()?.to_string_lossy().into_owned();
            Some((name, serde_json::from_str(&text).ok()?))
        })
        .collect();
    out.sort_by_key(|a| a.0.to_lowercase());
    out
}

pub fn remove(dir: &Path, name: &str) {
    let _ = std::fs::remove_file(file(dir, name));
}
