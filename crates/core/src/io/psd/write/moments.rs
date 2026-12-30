//! A layer's metadata: what the file it came from had, and how the layer is
//! in each layer comp.

use super::Block;
use super::desc::{Desc, Val};
use super::layers::Source;
use super::out::Out;
use super::resources::comp_number;
use crate::doc::Layer;

/// The metadata block: what the file had, and the layer's part in comps.
pub fn moments(source: &Source, layer: &Layer, kept: Vec<(Vec<u8>, bool)>) -> Option<Block> {
    let doc = source.doc;
    let same = source.file.is_some_and(|f| f.comps == doc.extras.comps);
    let mut items: Vec<Vec<u8>> = kept
        .into_iter()
        .filter(|(_, comps)| !comps || same)
        .map(|i| i.0)
        .collect();
    if !same && !doc.extras.comps.is_empty() {
        let settings = doc.extras.comps.iter().filter_map(|c| {
            let state = c.states.iter().find(|s| s.layer == layer.id)?;
            let by = |now: i32, then: i32| Val::Int(then - now);
            let moved = Desc::new("null")
                .with("Hrzn", by(layer.props.offset.0, state.offset.0))
                .with("Vrtc", by(layer.props.offset.1, state.offset.1));
            Some(
                Desc::new("null")
                    .with("enab", Val::Bool(state.visible))
                    .with("Ofst", Val::Obj(moved))
                    .with("compList", Val::List(vec![Val::Int(comp_number(c.id))])),
            )
        });
        let number = source.numbers.get(&layer.id).copied().unwrap_or(0);
        let d = Desc::new("null")
            .with("LyrI", Val::Int(number as i32))
            .with("layerSettings", Val::list(settings));
        let mut out = Out::default();
        out.put(b"8BIMcmls");
        out.u32(0);
        out.section(false, 1, |o| o.put(&d.block()));
        items.push(out.bytes);
    }
    if items.is_empty() {
        return None;
    }
    let mut out = Out::default();
    out.u32(items.len() as u32);
    items.iter().for_each(|i| out.put(i));
    Some((*b"shmd", out.bytes))
}
