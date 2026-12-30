//! Dragging mask thumbnails and layer names in the Layers panel.

#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use common::{App, run_command, settle, with_document};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon_core::LayerId;
use photogon_core::doc::{MaskStart, add_mask};

/// A two-layer document: the top layer has a mask.
fn masked() -> (App, LayerId) {
    let mut h = with_document(100, 100);
    run_command(&mut h, Command::NewLayer);
    let tab = h.state_mut().tab_mut().unwrap();
    let id = tab.doc.active.unwrap();
    tab.edit("mask", |doc| add_mask(doc, id, MaskStart::RevealAll));
    tab.mask_of = Some(id);
    (h, id)
}

#[test]
fn dragging_a_mask_thumbnail_onto_another_layer_moves_it() {
    let (mut h, id) = masked();
    let below = h.state().tab().unwrap().doc.below(id).unwrap();
    settle(&mut h);
    let from = h.get_by_label("Edit mask of Layer 1").rect().center();
    let to = h
        .get_by_role_and_label(egui::Role::Button, "Background")
        .rect()
        .center();
    // Press on the thumbnail, move over the other layer, let go there.
    h.hover_at(from);
    h.step();
    common::button(&mut h, from, true);
    h.step();
    for i in 1..=3 {
        h.hover_at(from + (to - from) * (i as f32 / 3.0));
        h.step();
    }
    common::button(&mut h, to, false);
    settle(&mut h);
    let doc = &h.state().tab().unwrap().doc;
    assert!(doc.layer(id).unwrap().mask.is_none(), "taken from Layer 1");
    assert!(
        doc.layer(below).unwrap().mask.is_some(),
        "now on the background"
    );
}

#[test]
fn dragging_a_layer_name_still_reorders_layers() {
    let mut h = with_document(60, 60);
    run_command(&mut h, Command::NewLayer);
    settle(&mut h);
    let order = |h: &App| h.state().tab().unwrap().doc.siblings(None).to_vec();
    let before = order(&h);
    assert_eq!(before.len(), 2);
    let button = |h: &App, name: &str| h.get_by_role_and_label(egui::Role::Button, name).rect();
    let from = button(&h, "Layer 1").center();
    let target = button(&h, "Background");
    // Let go on the lower half of the Background row: Layer 1 goes under it.
    let to = egui::pos2(target.center().x, target.bottom() - 2.0);
    h.hover_at(from);
    h.step();
    common::button(&mut h, from, true);
    h.step();
    for i in 1..=3 {
        h.hover_at(from + (to - from) * (i as f32 / 3.0));
        h.step();
    }
    common::button(&mut h, to, false);
    settle(&mut h);
    let after = order(&h);
    assert_eq!(after.len(), 2);
    assert_ne!(before, after, "the order changed");
}
