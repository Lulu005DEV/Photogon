//! The colour swatches, read from and kept in the settings folder.

use std::path::PathBuf;

use photogon_core::fill::swatches::{self, Swatch};

pub struct SwatchLibrary {
    pub list: Vec<Swatch>,
    file: Option<PathBuf>,
    /// The text in the swatch name box.
    pub name: String,
    /// A colour was changed and is not on disk yet.
    changed: bool,
}

impl Default for SwatchLibrary {
    fn default() -> Self {
        Self {
            list: swatches::builtin(),
            file: None,
            name: String::new(),
            changed: false,
        }
    }
}

impl SwatchLibrary {
    pub fn load(dir: Option<PathBuf>) -> (Self, Vec<String>) {
        let file = dir.map(|d| d.join("swatches.json"));
        let (list, notes) = file
            .as_deref()
            .map_or_else(|| (swatches::builtin(), Vec::new()), swatches::load);
        let this = Self {
            list,
            file,
            name: String::new(),
            changed: false,
        };
        (this, notes)
    }

    /// Adds a swatch and writes the list. Returns a note if that failed.
    pub fn add(&mut self, color: [u8; 4], name: &str) -> Option<String> {
        let name = if name.trim().is_empty() {
            photogon_core::color::to_hex(color)
        } else {
            name.trim().to_owned()
        };
        self.list.push(Swatch { name, color });
        self.write()
    }

    /// Adds the swatches of a file, but for those that are there already.
    pub fn add_all(&mut self, new: Vec<Swatch>) -> Option<String> {
        for swatch in new {
            if !self.list.contains(&swatch) {
                self.list.push(swatch);
            }
        }
        self.write()
    }

    pub fn remove(&mut self, index: usize) -> Option<String> {
        if index < self.list.len() {
            self.list.remove(index);
        }
        self.write()
    }

    /// Changes a swatch's color. `settle` writes it, once it stops changing.
    pub fn recolor(&mut self, index: usize, color: [u8; 4]) {
        if let Some(s) = self.list.get_mut(index) {
            s.color = color;
            self.changed = true;
        }
    }

    /// Writes colors changed since the last time.
    pub fn settle(&mut self) -> Option<String> {
        std::mem::take(&mut self.changed)
            .then(|| self.write())
            .flatten()
    }

    pub fn reset(&mut self) -> Option<String> {
        self.list = swatches::builtin();
        self.write()
    }

    fn write(&self) -> Option<String> {
        let file = self.file.as_deref()?;
        swatches::save(file, &self.list)
            .err()
            .map(|e| format!("The swatches could not be saved to disk: {e}"))
    }
}
