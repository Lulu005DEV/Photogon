//! Linked smart objects: the original is a file of its own, which can be
//! read again when it has changed. A copy of its pixels stays in the
//! document, so it still opens when the file is gone.

use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use super::{Document, LayerId, LayerKind, Source};

/// The file, and how it was when it was last read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    pub path: PathBuf,
    /// Milliseconds since 1970.
    modified: u64,
    size: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkState {
    Same,
    /// The file is another than the one that was read.
    Changed,
    Missing,
}

impl Link {
    /// A link to a file as it is now; `None` if it cannot be read.
    pub fn to(path: &Path) -> Option<Self> {
        let facts = std::fs::metadata(path).ok().filter(|m| m.is_file())?;
        let modified = facts.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
        Some(Self {
            path: path.to_owned(),
            modified: modified.as_millis() as u64,
            size: facts.len(),
        })
    }

    pub fn state(&self) -> LinkState {
        match Self::to(&self.path) {
            None => LinkState::Missing,
            Some(now) if now == *self => LinkState::Same,
            Some(_) => LinkState::Changed,
        }
    }
}

impl Document {
    /// The original a smart layer draws.
    pub fn source_of(&self, id: LayerId) -> Option<&Source> {
        match &self.layer(id)?.props.kind {
            LayerKind::Smart(spec) => self.source(spec.source),
            _ => None,
        }
    }

    /// Links original `id` to a file, or keeps it in the document only.
    pub fn set_link(&mut self, id: u32, link: Option<Link>) -> bool {
        let source = self.extras.sources.iter_mut().find(|s| s.id == id);
        source.is_some_and(|s| {
            let changed = s.link != link;
            s.link = link;
            changed
        })
    }

    /// The linked originals that layers draw and whose files are in `state`.
    pub fn links(&self, state: LinkState) -> Vec<(u32, PathBuf)> {
        let found = self.extras.sources.iter().filter_map(|s| {
            let link = s.link.as_ref()?;
            let wanted = !self.smart_users(s.id).is_empty() && link.state() == state;
            wanted.then(|| (s.id, link.path.clone()))
        });
        found.collect()
    }
}
