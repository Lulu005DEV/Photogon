//! The recovery folder: autosaved copies of unsaved documents, each with a
//! small `.json` note naming the document it came from.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// A document left behind by a session that did not close properly.
#[derive(Clone, Debug, PartialEq)]
pub struct Recovered {
    pub file: PathBuf,
    pub name: String,
}

#[derive(Serialize, Deserialize)]
struct Note {
    name: String,
}

/// The autosave file of one tab in one session.
pub fn file_for(dir: &Path, session: &str, tab: u64) -> PathBuf {
    dir.join(format!("{session}-tab{tab}.photogon"))
}

fn note_for(file: &Path) -> PathBuf {
    file.with_extension("json")
}

pub fn write_note(file: &Path, name: &str) -> std::io::Result<()> {
    let note = Note {
        name: name.to_owned(),
    };
    let text = serde_json::to_string(&note).map_err(std::io::Error::other)?;
    crate::settings::write_replacing(&note_for(file), text.as_bytes())
}

/// Every recovery file in the folder, oldest name first.
pub fn scan(dir: &Path) -> Vec<Recovered> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found: Vec<Recovered> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| photogon_core::io::is_project(p))
        .map(|file| {
            let named = std::fs::read_to_string(note_for(&file))
                .ok()
                .and_then(|t| serde_json::from_str::<Note>(&t).ok());
            let name = named.map_or_else(|| "Recovered document".to_owned(), |n| n.name);
            Recovered { file, name }
        })
        .collect();
    found.sort_by(|a, b| a.file.cmp(&b.file));
    found
}

/// Deletes a recovery file and its note. Missing files are fine.
pub fn remove(file: &Path) {
    let _ = std::fs::remove_file(file);
    let _ = std::fs::remove_file(note_for(file));
}
