//! The shared font library, loaded off the UI thread at start-up.

use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use photogon_core::text::FontLibrary;

struct Loaded {
    library: Arc<Mutex<FontLibrary>>,
    families: Vec<String>,
    standard: String,
}

#[derive(Clone, Default)]
pub struct Fonts(Arc<OnceLock<Loaded>>);

/// egui's own fonts, so text works even with no system fonts at all.
pub fn bundled() -> Vec<Vec<u8>> {
    let definitions = egui::FontDefinitions::default();
    let mut names: Vec<&String> = definitions.font_data.keys().collect();
    // The readable sans serif goes first to become the fallback.
    names.sort_by_key(|n| !n.starts_with("Ubuntu"));
    names
        .iter()
        .filter_map(|n| definitions.font_data.get(*n))
        .map(|data| data.font.as_ref().as_ref().to_vec())
        .collect()
}

fn build() -> Loaded {
    let library = FontLibrary::new(bundled());
    let families = library.families();
    let standard = library.standard().to_owned();
    Loaded {
        standard,
        library: Arc::new(Mutex::new(library)),
        families,
    }
}

impl Fonts {
    pub fn load() -> Self {
        let fonts = Self::default();
        let shared = fonts.clone();
        std::thread::spawn(move || {
            shared.0.get_or_init(build);
        });
        fonts
    }

    /// Waits for loading to finish if necessary.
    pub fn library(&self) -> MutexGuard<'_, FontLibrary> {
        self.0
            .get_or_init(build)
            .library
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// The same library, for work that runs on a thread of its own (batches
    /// and scripts). Waits for loading to finish if necessary.
    pub fn shared(&self) -> photogon_core::automate::Fonts {
        Arc::clone(&self.0.get_or_init(build).library)
    }

    /// The family text has when none was chosen.
    pub fn standard(&self) -> &str {
        self.0.get().map_or("", |l| &l.standard)
    }

    /// Family names, or nothing while still loading.
    pub fn families(&self) -> &[String] {
        self.0.get().map_or(&[], |l| &l.families)
    }
}
