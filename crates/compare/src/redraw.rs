//! Drawing again what a file brings ready made. A PSD keeps the pixels
//! Photoshop drew for text, shapes and smart objects, and Photogon shows them
//! until something changes. That they match says nothing about Photogon, so
//! they are measured a second time from their settings alone.

use std::collections::BTreeSet;

use photogon_core::doc::{Document, LayerKind, TextSpec};
use photogon_core::text::FontLibrary;
use photogon_core::transform::refresh;

/// Draws every text, shape and smart layer of `doc` again. False if there is
/// none; an error if this computer lacks what is needed.
pub fn redraw(doc: &mut Document, fonts: &mut FontLibrary) -> Result<bool, String> {
    let mut lacking = BTreeSet::new();
    let mut ids = Vec::new();
    for layer in doc.layers().filter(|l| l.props.visible) {
        match &layer.props.kind {
            LayerKind::Text(spec) => lacking.extend(missing(spec, fonts)),
            LayerKind::Shape(_) => {}
            LayerKind::Smart(spec) if doc.source(spec.source).is_some() => {}
            _ => continue,
        }
        ids.push(layer.id);
    }
    if !lacking.is_empty() {
        let names: Vec<String> = lacking.into_iter().collect();
        return Err(format!("not installed here: {}", names.join(", ")));
    }
    for &id in &ids {
        refresh(doc, id, fonts);
    }
    Ok(!ids.is_empty())
}

/// The fonts of a text that are not on this computer.
fn missing(spec: &TextSpec, fonts: &FontLibrary) -> Vec<String> {
    let own = std::iter::once(&spec.family);
    let runs = spec.runs.iter().filter_map(|r| r.style.family.as_ref());
    own.chain(runs)
        .filter(|name| !name.is_empty() && !fonts.has_family(name))
        .cloned()
        .collect()
}
