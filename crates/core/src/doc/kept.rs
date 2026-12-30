//! What a PSD held that Photogon does not understand or keeps in another
//! form. It is written back for the parts of the picture that did not
//! change since the file was opened, so that nothing is lost without a word.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::{Layer, LayerId, Source};

/// A block of a PSD: its four letters and what it holds.
pub type KeptBlock = ([u8; 4], Vec<u8>);

/// One layer: how it was when the file was opened, and its blocks.
#[derive(Clone, Debug)]
pub struct KeptLayer {
    pub was: Layer,
    pub blocks: Vec<KeptBlock>,
}

/// A file inside the PSD, for a smart object.
#[derive(Clone, Debug)]
pub struct KeptSource {
    pub was: Source,
    /// Its name in the file.
    pub id: String,
}

#[derive(Clone, Debug, Default)]
pub struct KeptFile {
    /// Color mode, bits per channel and size of the file, which its layers'
    /// blocks depend on.
    pub mode: u16,
    pub bits: u16,
    pub size: (u32, u32),
    pub resources: Vec<(u16, String, Vec<u8>)>,
    pub blocks: Vec<KeptBlock>,
    pub layers: BTreeMap<LayerId, KeptLayer>,
    /// The file's names for its patterns, by their numbers here.
    pub patterns: BTreeMap<u32, String>,
    pub sources: Vec<KeptSource>,
    pub comps: Vec<super::LayerComp>,
}

/// Shared by all states of the document.
#[derive(Clone, Debug)]
pub struct Kept(pub Arc<KeptFile>);

impl PartialEq for Kept {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl KeptFile {
    /// The source with this number if it still is what the file had.
    pub fn source(&self, now: &Source) -> Option<&KeptSource> {
        self.sources.iter().find(|s| s.was == *now)
    }

    pub fn block(&self, key: &[u8; 4]) -> Option<&[u8]> {
        let found = self.blocks.iter().find(|b| b.0 == *key);
        found.map(|b| b.1.as_slice())
    }
}
