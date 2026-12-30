//! Fill layers and the Layer Comps section through the UI.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, pixel, run_command, settle, with_document};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon_core::LayerKind;

const WHITE: [u8; 4] = [255; 4];

fn kind(h: &App) -> LayerKind {
    let doc = &h.state().tab().unwrap().doc;
    doc.active_layer().unwrap().props.kind.clone()
}

fn click(h: &mut App, label: &str) {
    h.get_by_label(label).click();
    settle(h);
}

/// A color fill layer, taking the color the picker opens with.
fn solid_fill(h: &mut App) {
    run_command(h, Command::NewFillSolid);
    click(h, "OK");
    assert!(!photogon::color_picker::is_open(&h.ctx));
}

#[test]
fn cancelling_the_color_picker_takes_a_new_color_fill_back() {
    let mut h = with_document(600, 400);
    let count = |h: &App| h.state().tab().unwrap().doc.layers().count();
    let (layers, steps) = (count(&h), common::steps(&h));
    run_command(&mut h, Command::NewFillSolid);
    assert!(photogon::color_picker::is_open(&h.ctx));
    assert_eq!(count(&h), layers + 1);
    click(&mut h, "Cancel");
    assert_eq!((count(&h), common::steps(&h)), (layers, steps));
    solid_fill(&mut h);
    let doc = &h.state().tab().unwrap().doc;
    let layer = doc.active_layer().unwrap();
    assert_eq!(layer.props.name, "Color Fill 1");
    assert!(layer.mask.is_some());
    assert_eq!(common::steps(&h), steps + 1);
}

#[test]
fn a_new_fill_layer_covers_the_page_and_undo_removes_it() {
    let mut h = with_document(120, 80);
    h.state_mut().foreground = [200, 30, 30, 255];
    solid_fill(&mut h);
    assert!(matches!(kind(&h), LayerKind::Fill(_)));
    assert_eq!(pixel(&h, 60, 40), [200, 30, 30, 255]);
    assert_eq!(pixel(&h, 0, 0), [200, 30, 30, 255]);
    run_command(&mut h, Command::Undo);
    assert_eq!(pixel(&h, 60, 40), WHITE);
}

#[test]
fn a_fill_layer_can_be_switched_to_a_gradient_in_properties() {
    let mut h = with_document(120, 80);
    h.state_mut().foreground = [0, 0, 0, 255];
    h.state_mut().background = [255, 255, 255, 255];
    solid_fill(&mut h);
    assert_eq!(pixel(&h, 5, 40), [0, 0, 0, 255]);
    click(&mut h, "Gradient");
    assert!(matches!(kind(&h), LayerKind::Fill(f) if f.label() == "Gradient"));
    let (top, bottom) = (pixel(&h, 60, 2), pixel(&h, 60, 77));
    assert_ne!(
        top, bottom,
        "{top:?} {bottom:?}: a gradient changes across the page"
    );
    click(&mut h, "Pattern");
    assert!(matches!(kind(&h), LayerKind::Fill(f) if f.label() == "Pattern"));
}

#[test]
fn rasterize_turns_a_fill_into_pixels() {
    let mut h = with_document(60, 40);
    h.state_mut().foreground = [10, 120, 200, 255];
    solid_fill(&mut h);
    assert!(Command::Rasterize.enabled(h.state()));
    run_command(&mut h, Command::Rasterize);
    assert!(matches!(kind(&h), LayerKind::Raster));
    assert_eq!(pixel(&h, 30, 20), [10, 120, 200, 255]);
    assert!(!Command::Rasterize.enabled(h.state()));
}

fn open_comps(h: &mut App) {
    common::only_panel(h, photogon::workspace::layout::PanelId::LayerComps);
}

fn comps(h: &App) -> usize {
    h.state().tab().unwrap().doc.extras.comps.len()
}

#[test]
fn layer_comps_save_apply_update_rename_and_delete() {
    let mut h = with_document(60, 40);
    h.state_mut().foreground = [255, 0, 0, 255];
    solid_fill(&mut h);
    open_comps(&mut h);
    click(&mut h, "New Comp");
    assert_eq!(comps(&h), 1);

    // Hide the fill, then apply the comp to get it back.
    let id = h.state().tab().unwrap().doc.active.unwrap();
    h.state_mut().tab_mut().unwrap().edit("Hide", |doc| {
        doc.layer_mut(id).unwrap().props.visible = false;
    });
    settle(&mut h);
    assert_eq!(pixel(&h, 5, 5), WHITE);
    let steps = h.state().tab().unwrap().history.applied();
    click(&mut h, "Layer Comp 1");
    assert_eq!(pixel(&h, 5, 5), [255, 0, 0, 255]);
    assert_eq!(h.state().tab().unwrap().history.applied(), steps + 1);
    run_command(&mut h, Command::Undo);
    assert_eq!(pixel(&h, 5, 5), WHITE, "applying a comp can be undone");

    click(&mut h, "Update Comp");
    assert_eq!(comps(&h), 1);
    click(&mut h, "Delete Comp");
    assert_eq!(comps(&h), 0);
}
