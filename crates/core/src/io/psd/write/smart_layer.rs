//! A smart object among the layers: its blocks, the file inside it, and what
//! its filters work on.

use super::book::unique;
use super::inside::{Filtered, inner};
use super::layers::Source;
use super::{Block, Notes, smart};
use crate::doc::{Layer, SmartSpec};

pub fn smart_blocks<'a>(
    source: &mut Source<'a>,
    layer: &'a Layer,
    spec: &'a SmartSpec,
    notes: &mut Notes,
) -> Vec<Block> {
    let doc = source.doc;
    let Some(original) = doc.source(spec.source) else {
        return Vec::new();
    };
    let dpi = doc.info.dpi;
    // The file inside is the old one as long as nobody changed it.
    let old = source
        .file
        .and_then(|f| f.source(original))
        .map(|s| s.id.clone());
    let file = old.or_else(|| {
        let made = source
            .inner
            .entry(spec.source)
            .or_insert_with(|| inner(original, dpi));
        made.as_ref().map(|i| i.id.clone())
    });
    let Some(file) = file else {
        notes.add("The file inside a smart object could not be written, so it is saved as pixels");
        return Vec::new();
    };
    let names = smart::Names {
        place: unique((layer.id.0, &file)),
        file,
    };
    if original.link.is_some() {
        notes.add("A linked file is saved inside the PSD, not as a link");
    }
    match smart::blocks(spec, original, layer.props.offset, dpi, &names) {
        Ok(all) => {
            if !spec.filters.is_empty() {
                source.filtered.push(Filtered {
                    place: names.place,
                    before: doc.unfiltered(layer.id),
                    mask: spec.filter_mask.plane.as_ref(),
                    offset: layer.props.offset,
                });
            }
            all
        }
        Err(why) => {
            notes.add(&why);
            // Its file is of no use to anyone then.
            Vec::new()
        }
    }
}
