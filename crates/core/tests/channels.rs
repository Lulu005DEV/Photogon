//! Alpha and spot channels: saving and loading selections, undo, the project
//! file and the PSD warning.

#![allow(clippy::unwrap_used)]

use photogon_core::doc::{ChannelKind, Document};
use photogon_core::history::History;
use photogon_core::io::project;
use photogon_core::select::{self, SelectOp, rectangle};
use photogon_core::{IRect, Plane};

fn doc_with_selection() -> Document {
    let mut doc = Document::new(100, 80, Some([255; 4]));
    let canvas = doc.canvas();
    select::apply(
        &mut doc,
        rectangle(canvas, IRect::new(10, 10, 40, 30)),
        SelectOp::Replace,
        0.0,
    );
    doc
}

fn value(doc: &Document, id: photogon_core::doc::ChannelId, x: i32, y: i32) -> u8 {
    doc.channel(id).unwrap().plane.get(x, y)
}

#[test]
fn a_selection_is_saved_to_a_channel_and_loaded_back() {
    let mut doc = doc_with_selection();
    let id = doc.save_selection(None, SelectOp::Replace).unwrap();
    assert_eq!(doc.channel(id).unwrap().name, "Alpha 1");
    assert_eq!((value(&doc, id, 20, 20), value(&doc, id, 5, 5)), (255, 0));
    select::deselect(&mut doc);
    assert!(doc.load_selection(id, SelectOp::Replace, false));
    assert_eq!(doc.selection.as_ref().unwrap().get(20, 20), 255);
    assert!(doc.load_selection(id, SelectOp::Replace, true));
    let inverted = doc.selection.as_ref().unwrap();
    assert_eq!((inverted.get(20, 20), inverted.get(5, 5)), (0, 255));
}

#[test]
fn saving_into_an_existing_channel_combines() {
    let mut doc = doc_with_selection();
    let id = doc.save_selection(None, SelectOp::Replace).unwrap();
    let canvas = doc.canvas();
    select::apply(
        &mut doc,
        rectangle(canvas, IRect::new(40, 10, 40, 30)),
        SelectOp::Replace,
        0.0,
    );
    doc.save_selection(Some(id), SelectOp::Add).unwrap();
    assert_eq!(
        (value(&doc, id, 20, 20), value(&doc, id, 70, 20)),
        (255, 255)
    );
    doc.save_selection(Some(id), SelectOp::Subtract).unwrap();
    assert_eq!((value(&doc, id, 20, 20), value(&doc, id, 70, 20)), (255, 0));
}

#[test]
fn spot_channels_duplicates_and_inversion() {
    let mut doc = doc_with_selection();
    let spot = ChannelKind::Spot {
        color: [200, 30, 30, 255],
        solidity: 80,
    };
    let a = doc.add_channel(None, spot, Plane::new(0));
    assert_eq!(doc.channel(a).unwrap().name, "Spot 1");
    let c = doc.channel(a).unwrap().clone();
    let b = doc.add_channel(Some(format!("{} copy", c.name)), c.kind, c.plane);
    assert_eq!(doc.channel(b).unwrap().name, "Spot 1 copy");
    assert!(doc.invert_channel(b));
    assert_eq!((value(&doc, a, 1, 1), value(&doc, b, 1, 1)), (0, 255));
    assert!(doc.remove_channel(a) && !doc.remove_channel(a));
    assert_eq!(doc.channels().len(), 1);
}

#[test]
fn channel_changes_are_undoable_and_share_unchanged_tiles() {
    let before = doc_with_selection();
    let mut after = before.clone();
    after.save_selection(None, SelectOp::Replace).unwrap();
    let mut history = History::default();
    assert!(history.commit("Save Selection", &before, &after));
    history.undo(&mut after);
    assert!(after.channels().is_empty());
    history.redo(&mut after);
    assert_eq!(after.channels().len(), 1);
    // Renaming alone is a step too, and the plane is not copied.
    let mut renamed = after.clone();
    let id = renamed.channels()[0].id;
    renamed.channel_mut(id).unwrap().name = "Mask".into();
    assert!(history.commit("Rename Channel", &after, &renamed));
    assert!(
        renamed
            .channel(id)
            .unwrap()
            .plane
            .same_as(&after.channel(id).unwrap().plane)
    );
}

#[test]
fn channels_survive_the_project_file() {
    let mut doc = doc_with_selection();
    let a = doc.save_selection(None, SelectOp::Replace).unwrap();
    let spot = ChannelKind::Spot {
        color: [10, 200, 90, 255],
        solidity: 40,
    };
    let b = doc.add_channel(Some("Gold".into()), spot, doc.selection.clone().unwrap());
    doc.channel_mut(b).unwrap().visible = true;
    let back = project::from_bytes(&project::to_bytes(&doc).unwrap())
        .unwrap()
        .doc;
    assert_eq!(back.channels().len(), doc.channels().len());
    for (a, b) in back.channels().iter().zip(doc.channels()) {
        assert_eq!(
            (a.id, &a.name, a.kind, a.visible),
            (b.id, &b.name, b.kind, b.visible)
        );
        assert_eq!(
            a.plane.read_rect(doc.canvas()),
            b.plane.read_rect(doc.canvas())
        );
    }
    assert_eq!(value(&back, a, 20, 20), 255);
    assert_eq!(back.channel(b).unwrap().kind, spot);
    // A channel made after loading does not reuse a number.
    let mut back = back;
    let c = back.add_channel(None, ChannelKind::Alpha, Plane::new(0));
    assert!(c > b);
}

#[test]
fn a_psd_keeps_channels_and_grayscale() {
    let mut doc = doc_with_selection();
    doc.save_selection(None, SelectOp::Replace).unwrap();
    doc.convert_mode(&photogon_core::mode::ModeRequest::Gray)
        .unwrap();
    let (bytes, warnings) = photogon_core::io::psd::to_bytes(&doc).unwrap();
    assert!(
        !warnings.iter().any(|w| w.contains("channel")),
        "{warnings:?}"
    );
    let back = photogon_core::io::psd::from_bytes(&bytes).unwrap().doc;
    assert_eq!(back.info.mode, doc.info.mode);
    let (a, b) = (&doc.channels()[0], &back.channels()[0]);
    assert_eq!(a.name, b.name);
    let all = |c: &photogon_core::doc::Channel| c.plane.read_rect(doc.canvas());
    assert_eq!(all(a), all(b));
}
