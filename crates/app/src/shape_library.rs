//! Custom shapes: a few plain starters plus the ones you draw and save. Yours
//! are kept in the settings folder.

use std::path::PathBuf;

use photogon_core::doc::{PathCmd, PenPath};
use photogon_core::vector::custom::{self, CustomShape, starters};

#[derive(Default)]
pub struct ShapeLibrary {
    /// Shapes drawn by the user.
    pub mine: Vec<CustomShape>,
    starters: Vec<CustomShape>,
    file: Option<PathBuf>,
}

impl ShapeLibrary {
    pub fn load(dir: Option<PathBuf>) -> (Self, Vec<String>) {
        let file = dir.map(|d| d.join("custom-shapes.json"));
        let (mine, notes) = match &file {
            Some(f) => custom::load(f),
            None => (Vec::new(), Vec::new()),
        };
        let lib = Self {
            mine,
            starters: starters(),
            file,
        };
        (lib, notes)
    }

    /// Starters first, then yours.
    pub fn all(&self) -> impl Iterator<Item = &CustomShape> {
        self.starters.iter().chain(self.mine.iter())
    }

    pub fn find(&self, name: &str) -> Option<&CustomShape> {
        self.all().find(|s| s.name == name)
    }

    pub fn is_starter(&self, name: &str) -> bool {
        self.starters.iter().any(|s| s.name == name)
    }

    /// Saves a drawing under `name` (a repeated name replaces the old one).
    /// Returns the name used, or `None` if the outline is empty.
    pub fn define(&mut self, name: &str, path: &PenPath) -> Option<String> {
        let name = name.trim();
        let name = if name.is_empty() {
            "Custom shape"
        } else {
            name
        };
        let shape = CustomShape::from_pen(name, path)?;
        self.mine.retain(|s| s.name != name);
        self.mine.push(shape);
        Some(name.to_owned())
    }

    /// Adds shapes from a file; a repeated name replaces the old one.
    pub fn add(&mut self, new: CustomShape) {
        self.mine.retain(|s| s.name != new.name);
        self.mine.push(new);
    }

    pub fn remove(&mut self, name: &str) -> bool {
        let before = self.mine.len();
        self.mine.retain(|s| s.name != name);
        before != self.mine.len()
    }

    /// Writes the library. Returns a note if that failed.
    pub fn write(&self) -> Option<String> {
        let file = self.file.as_deref()?;
        custom::save(file, &self.mine)
            .err()
            .map(|e| format!("The custom shapes could not be saved to disk: {e}"))
    }

    pub fn commands(&self, name: &str) -> Option<Vec<PathCmd>> {
        self.find(name).map(|s| s.commands.clone())
    }
}
