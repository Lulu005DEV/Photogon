//! The patterns saved on disk, beside the ones built in, and the choice of
//! which one the Paint Bucket and Pattern Stamp use.

use std::collections::HashMap;
use std::path::PathBuf;

use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use photogon_core::fill::pattern_files;
use photogon_core::fill::{Builtin, Pattern};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum PatternChoice {
    Builtin(Builtin),
    /// A pattern of the person's own, by name.
    Saved(String),
}

impl Default for PatternChoice {
    fn default() -> Self {
        Self::Builtin(Builtin::Checker)
    }
}

#[derive(Default)]
pub struct PatternLibrary {
    pub saved: Vec<Pattern>,
    dir: Option<PathBuf>,
    /// The text in the pattern name box.
    pub name: String,
    pictures: HashMap<String, TextureHandle>,
}

impl PatternLibrary {
    pub fn load(dir: Option<PathBuf>) -> (Self, Vec<String>) {
        let (saved, notes) = dir
            .as_deref()
            .map_or_else(|| (Vec::new(), Vec::new()), pattern_files::load_all);
        let this = Self {
            saved,
            dir,
            ..Self::default()
        };
        (this, notes)
    }

    /// The tile a choice stands for, if it still exists.
    pub fn tile(&self, choice: &PatternChoice) -> Option<Pattern> {
        match choice {
            PatternChoice::Builtin(b) => Some(b.pattern()),
            PatternChoice::Saved(name) => self.saved.iter().find(|p| &p.name == name).cloned(),
        }
    }

    /// Adds or replaces a saved pattern. Returns a note if it could not be
    /// written to disk.
    pub fn add(&mut self, new: Pattern) -> Option<String> {
        let note = self
            .dir
            .as_deref()
            .and_then(|d| pattern_files::save(d, &new).err())
            .map(|e| {
                format!(
                    "The pattern \"{}\" could not be saved to disk: {e}",
                    new.name
                )
            });
        self.pictures.remove(&new.name);
        self.saved.retain(|p| p.name != new.name);
        self.saved.push(new);
        self.saved.sort_by_key(|p| p.name.to_lowercase());
        note
    }

    pub fn remove(&mut self, name: &str) {
        self.saved.retain(|p| p.name != name);
        self.pictures.remove(name);
        if let Some(dir) = &self.dir {
            pattern_files::remove(dir, name);
        }
    }

    pub fn free_name(&self, base: &str) -> String {
        let mut n = 1;
        let mut name = format!("{base} {n}");
        while self.saved.iter().any(|p| p.name == name) {
            n += 1;
            name = format!("{base} {n}");
        }
        name
    }

    /// A small picture of the tile, made once and kept.
    pub fn picture(&mut self, ctx: &Context, tile: &Pattern) -> TextureHandle {
        let key = format!("{}:{}", tile.name, tile.w);
        self.pictures
            .entry(key.clone())
            .or_insert_with(|| {
                let raw: Vec<u8> = tile.pixels.iter().flatten().copied().collect();
                let size = [tile.w as usize, tile.h as usize];
                let image = ColorImage::from_rgba_unmultiplied(size, &raw);
                ctx.load_texture(key, image, TextureOptions::NEAREST)
            })
            .clone()
    }
}
