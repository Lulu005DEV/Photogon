//! The brush presets kept on disk and offered in the Brushes panel and in
//! Brush Settings, sorted into folders.

use std::collections::HashMap;
use std::path::PathBuf;

use egui::TextureHandle;
use photogon_core::paint::library::{FOLDERS, library};
use photogon_core::paint::preset::{self, BrushPreset};

/// Where a preset that names no folder is listed.
pub const LOOSE: &str = "My Brushes";

/// A brush as the panels list it.
#[derive(Clone, Debug)]
pub struct Listed {
    pub preset: BrushPreset,
    /// One of yours; the library's own cannot be renamed or deleted.
    pub own: bool,
}

impl Listed {
    /// The name its picture is kept under. A library brush keeps its own
    /// picture even if one of yours has its name.
    pub fn key(&self) -> String {
        if self.own {
            self.preset.name.clone()
        } else {
            format!("library:{}", self.preset.name)
        }
    }
}

#[derive(Default)]
pub struct BrushLibrary {
    pub presets: Vec<BrushPreset>,
    /// Where the files are; `None` keeps the presets for this run only.
    dir: Option<PathBuf>,
    /// The text in the preset name box.
    pub name: String,
    /// The brush last chosen for the current tool.
    pub chosen: Option<String>,
    /// The Brushes panel should scroll to the chosen brush.
    pub reveal: bool,
    /// What the Brushes panel is looking for.
    pub search: String,
    /// The little pictures of the tips, by name.
    pub tips: HashMap<String, TextureHandle>,
}

impl BrushLibrary {
    /// Reads the folder, and says what could not be read.
    pub fn load(dir: Option<PathBuf>) -> (Self, Vec<String>) {
        let (presets, notes) = dir
            .as_deref()
            .map_or_else(|| (Vec::new(), Vec::new()), preset::load_all);
        let library = Self {
            presets,
            dir,
            ..Self::default()
        };
        (library, notes)
    }

    /// Adds a preset, replacing one with the same name. Returns a note if it
    /// could not be written to disk.
    pub fn add(&mut self, new: BrushPreset) -> Option<String> {
        let note = self
            .dir
            .as_deref()
            .and_then(|d| preset::save(d, &new).err())
            .map(|e| format!("The brush \"{}\" could not be saved to disk: {e}", new.name));
        let slug = preset::slug(&new.name);
        self.tips.remove(&new.name);
        self.presets.retain(|p| preset::slug(&p.name) != slug);
        self.presets.push(new);
        self.presets.sort_by_key(|p| p.name.to_lowercase());
        note
    }

    pub fn remove(&mut self, name: &str) {
        let slug = preset::slug(name);
        self.tips.remove(name);
        self.presets.retain(|p| preset::slug(&p.name) != slug);
        if let Some(dir) = &self.dir {
            preset::remove(dir, name);
        }
        if self.chosen.as_deref() == Some(name) {
            self.chosen = None;
        }
    }

    pub fn contains(&self, name: &str) -> bool {
        let slug = preset::slug(name);
        self.presets.iter().any(|p| preset::slug(&p.name) == slug)
    }

    /// Moves a saved brush to another folder.
    pub fn move_to(&mut self, name: &str, folder: &str) -> Option<String> {
        let mut moved = self.presets.iter().find(|p| p.name == name)?.clone();
        moved.folder = folder.trim().to_owned();
        self.add(moved)
    }

    /// The folders in the order they are listed, each with its brushes: the
    /// library's four first, then yours by name. Brushes of yours in a
    /// folder named like one of the four are listed at the end of it.
    pub fn folders(&self) -> Vec<(String, Vec<Listed>)> {
        let mut all: Vec<(String, Vec<Listed>)> = FOLDERS
            .iter()
            .map(|f| ((*f).to_owned(), Vec::new()))
            .collect();
        let mine = self.presets.iter().map(|p| (p, true));
        for (p, own) in library().iter().map(|p| (p, false)).chain(mine) {
            let folder = match p.folder.trim() {
                "" => LOOSE,
                named => named,
            };
            let preset = p.clone();
            let listed = Listed { preset, own };
            match all.iter_mut().find(|(f, _)| f == folder) {
                Some((_, list)) => list.push(listed),
                None => all.push((folder.to_owned(), vec![listed])),
            }
        }
        all[FOLDERS.len()..].sort_by_key(|(f, _)| f.to_lowercase());
        all
    }

    /// The brush with this name: yours first, then the library's.
    pub fn find(&self, name: &str) -> Option<&BrushPreset> {
        let own = self.presets.iter().find(|p| p.name == name);
        own.or_else(|| library().iter().find(|p| p.name == name))
    }

    /// What Export Brushes writes: the brush chosen last if it is yours, or
    /// else all of yours.
    pub fn to_export(&self) -> Vec<String> {
        let chosen = self.chosen.clone().filter(|n| self.contains(n));
        match chosen {
            Some(name) => vec![name],
            None => self.presets.iter().map(|p| p.name.clone()).collect(),
        }
    }

    /// The name a brush of an imported file gets. One of the same name from
    /// the same folder is replaced; any other keeps its name.
    pub fn name_for(&self, name: &str, folder: &str, taken: &[String]) -> String {
        let mut own = name.to_owned();
        let mut n = 1;
        loop {
            let slug = preset::slug(&own);
            let same = self.presets.iter().find(|p| preset::slug(&p.name) == slug);
            let free = same.is_none_or(|p| p.folder == folder);
            if free && !taken.contains(&slug) {
                return own;
            }
            n += 1;
            own = format!("{name} {n}");
        }
    }

    /// `base`, or `base 2`, `base 3`… when that name is taken.
    pub fn free_name(&self, base: &str) -> String {
        let mut name = base.to_owned();
        let mut n = 1;
        while self.contains(&name) {
            n += 1;
            name = format!("{base} {n}");
        }
        name
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brushes_are_listed_by_folder_with_the_library_first() {
        const OWN: usize = FOLDERS.len();
        let mut lib = BrushLibrary::default();
        let make = |name: &str, folder: &str| BrushPreset {
            name: name.into(),
            folder: folder.into(),
            ..library()[0].clone()
        };
        lib.add(make("b", ""));
        lib.add(make("a", "Ink"));
        let names = |lib: &BrushLibrary| -> Vec<String> {
            lib.folders().into_iter().map(|(f, _)| f).collect()
        };
        assert_eq!(names(&lib)[..OWN], FOLDERS);
        assert_eq!(names(&lib)[OWN..], ["Ink", LOOSE]);
        assert!(lib.move_to("b", " Ink ").is_none());
        assert_eq!(names(&lib)[OWN..], ["Ink"]);
        assert_eq!(lib.folders()[OWN].1.len(), 2);
        lib.move_to("b", FOLDERS[1]);
        let dry = &lib.folders()[1].1;
        assert!(dry.last().is_some_and(|l| l.own && l.preset.name == "b"));
        assert!(!dry[0].own);
        assert!(lib.find("b").is_some() && lib.find("Grass").is_some());
        lib.chosen = Some("a".into());
        lib.remove("a");
        assert_eq!(lib.chosen, None);
    }
}
