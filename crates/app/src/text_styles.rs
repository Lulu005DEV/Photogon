//! Saved character and paragraph styles, kept in the settings folder.
//!
//! A style is a saved set of settings that is copied onto text when applied.
//! Changing a style later does not change text that already used it.

use std::path::PathBuf;

use photogon_core::doc::{CharStyle, ParaStyle, TextAlign};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CharPreset {
    pub name: String,
    pub style: CharStyle,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ParaPreset {
    pub name: String,
    pub align: Option<TextAlign>,
    pub style: ParaStyle,
}

#[derive(Default, Serialize, Deserialize)]
struct Saved {
    #[serde(default)]
    characters: Vec<CharPreset>,
    #[serde(default)]
    paragraphs: Vec<ParaPreset>,
}

#[derive(Default)]
pub struct TextStyleLibrary {
    pub characters: Vec<CharPreset>,
    pub paragraphs: Vec<ParaPreset>,
    file: Option<PathBuf>,
    /// The text in the name box.
    pub name: String,
}

impl TextStyleLibrary {
    pub fn load(dir: Option<PathBuf>) -> (Self, Vec<String>) {
        let file = dir.map(|d| d.join("type-styles.json"));
        let mut notes = Vec::new();
        let saved = match file.as_deref().map(std::fs::read_to_string) {
            Some(Ok(text)) => serde_json::from_str(&text).unwrap_or_else(|e| {
                notes.push(format!("The saved type styles could not be read: {e}"));
                Saved::default()
            }),
            _ => Saved::default(),
        };
        let this = Self {
            characters: saved.characters,
            paragraphs: saved.paragraphs,
            file,
            name: String::new(),
        };
        (this, notes)
    }

    /// Writes the lists. Returns a note if that failed.
    pub fn write(&self) -> Option<String> {
        let file = self.file.as_deref()?;
        let saved = Saved {
            characters: self.characters.clone(),
            paragraphs: self.paragraphs.clone(),
        };
        let text = serde_json::to_string_pretty(&saved).ok()?;
        std::fs::write(file, text)
            .err()
            .map(|e| format!("The type styles could not be saved to disk: {e}"))
    }

    fn name_or(&mut self, fallback: &str) -> String {
        let name = std::mem::take(&mut self.name);
        if name.trim().is_empty() {
            fallback.to_owned()
        } else {
            name.trim().to_owned()
        }
    }

    pub fn add_character(&mut self, style: CharStyle) -> Option<String> {
        let name = self.name_or(&format!("Character style {}", self.characters.len() + 1));
        self.characters.push(CharPreset { name, style });
        self.write()
    }

    pub fn add_paragraph(&mut self, style: ParaStyle, align: Option<TextAlign>) -> Option<String> {
        let name = self.name_or(&format!("Paragraph style {}", self.paragraphs.len() + 1));
        self.paragraphs.push(ParaPreset { name, align, style });
        self.write()
    }
}
