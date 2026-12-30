//! Finding the reference files.

use std::path::{Path, PathBuf};

/// A reference file and its name in the tables: its path from the folder that
/// holds the collection, with forward slashes on every system.
pub struct Reference {
    pub path: PathBuf,
    pub name: String,
}

/// What ag-psd's tests expect that program to write. It wrote these files
/// itself, though they carry Photoshop's name over from what it read.
const WRITTEN_BY_AG_PSD: &str = "/expected.psd";

/// The fonts that lie with the reference files, for the type in them.
pub fn fonts(root: &Path) -> Vec<Vec<u8>> {
    let found = std::fs::read_dir(root.join("fonts")).into_iter().flatten();
    let mut paths: Vec<PathBuf> = found.filter_map(|e| Some(e.ok()?.path())).collect();
    paths.sort();
    let known = paths.iter().filter(|p| is(p, &["ttf", "otf"]));
    known.filter_map(|p| std::fs::read(p).ok()).collect()
}

/// Every PSD and PSB under `root`, by name.
pub fn find(root: &Path) -> Result<Vec<Reference>, String> {
    let mut out = Vec::new();
    let mut folders = vec![(root.to_owned(), String::new())];
    while let Some((folder, inside)) = folders.pop() {
        let entries =
            std::fs::read_dir(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            let own = entry.file_name().to_string_lossy().into_owned();
            let name = if inside.is_empty() {
                own
            } else {
                format!("{inside}/{own}")
            };
            // Links are followed, so collections may lie elsewhere.
            if path.is_dir() {
                if !name.ends_with("/.git") {
                    folders.push((path, name));
                }
            } else if is(&path, &["psd", "psb"]) && !name.ends_with(WRITTEN_BY_AG_PSD) {
                out.push(Reference { path, name });
            }
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

fn is(path: &Path, kinds: &[&str]) -> bool {
    let kind = path.extension().map(|e| e.to_ascii_lowercase());
    kind.is_some_and(|e| kinds.iter().any(|k| e == *k))
}
