//! Keeps what the file holds, for writing back what did not change.

use std::sync::Arc;

use super::patterns_in::Patterns;
use super::raw::Raw;
use super::resources::named;
use crate::doc::kept::{Kept, KeptFile, KeptLayer, KeptSource};
use crate::doc::{Document, LayerId};

/// Blocks with the layers themselves, which are not kept a second time.
const LAYERS: [&[u8; 4]; 6] = [b"Lr16", b"Lr32", b"Layr", b"Mt16", b"Mt32", b"Mtrn"];

/// Files inside, by their names, with the number of the original each one
/// became.
pub type Opened = Vec<(String, u32)>;

pub fn read(
    raw: &Raw,
    bytes: &[u8],
    ids: &[(usize, LayerId)],
    patterns: Patterns,
    opened: &Opened,
    doc: &Document,
) -> Kept {
    let layers = ids.iter().filter_map(|&(at, id)| {
        let record = raw.layers.get(at)?;
        let blocks = record.blocks.iter().map(|b| (b.0, b.1.to_vec()));
        let was = doc.layer(id)?.clone();
        let blocks = blocks.collect();
        Some((id, KeptLayer { was, blocks }))
    });
    let sources = opened.iter().filter_map(|(id, number)| {
        Some(KeptSource {
            was: doc.source(*number)?.clone(),
            id: id.clone(),
        })
    });
    let blocks = raw.blocks.iter().filter(|b| !LAYERS.contains(&&b.0));
    Kept(Arc::new(KeptFile {
        mode: raw.mode,
        bits: raw.bits,
        size: (raw.width, raw.height),
        resources: named(bytes)
            .map(|(id, name, data)| (id, name, data.to_vec()))
            .collect(),
        blocks: blocks.map(|b| (b.0, b.1.to_vec())).collect(),
        layers: layers.collect(),
        patterns: patterns
            .into_iter()
            .map(|(name, number)| (number, name))
            .collect(),
        sources: sources.collect(),
        comps: doc.extras.comps.clone(),
    }))
}
