//! The gradients saved on disk, beside the ones built in.

use std::path::PathBuf;

use photogon_core::fill::library::{self, NamedRamp};

#[derive(Default)]
pub struct GradientLibrary {
    /// The ones the person saved.
    pub saved: Vec<NamedRamp>,
    dir: Option<PathBuf>,
    /// The text in the gradient name box.
    pub name: String,
    /// The stop being edited, in the editor and on the canvas.
    pub selected: usize,
}

impl GradientLibrary {
    pub fn load(dir: Option<PathBuf>) -> (Self, Vec<String>) {
        let (saved, notes) = dir
            .as_deref()
            .map_or_else(|| (Vec::new(), Vec::new()), library::load_all);
        let this = Self {
            saved,
            dir,
            ..Self::default()
        };
        (this, notes)
    }

    /// Adds or replaces a saved gradient. Returns a note if the file could
    /// not be written.
    pub fn add(&mut self, new: NamedRamp) -> Option<String> {
        let note = self
            .dir
            .as_deref()
            .and_then(|d| library::save(d, &new).err())
            .map(|e| {
                format!(
                    "The gradient \"{}\" could not be saved to disk: {e}",
                    new.name
                )
            });
        self.saved.retain(|g| g.name != new.name);
        self.saved.push(new);
        self.saved.sort_by_key(|g| g.name.to_lowercase());
        note
    }

    pub fn remove(&mut self, name: &str) {
        self.saved.retain(|g| g.name != name);
        if let Some(dir) = &self.dir {
            library::remove(dir, name);
        }
    }

    pub fn is_saved(&self, name: &str) -> bool {
        self.saved.iter().any(|g| g.name == name)
    }
}
