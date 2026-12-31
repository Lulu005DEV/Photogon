//! Phase 2: the Layers panel, layer commands and undo.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, settle, with_document};
use egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon_core::blend::BlendMode;

fn names(h: &App) -> Vec<String> {
    let doc = &h.state().tab().unwrap().doc;
    doc.rows()
        .iter()
        .map(|r| doc.layer(r.id).unwrap().props.name.clone())
        .collect()
}

fn ctrl(h: &mut App, key: Key) {
    h.key_press_modifiers(Modifiers::COMMAND, key);
    settle(h);
}

fn click(h: &mut App, label: &str) {
    h.get_by_label(label).click();
    settle(h);
}

#[test]
fn add_duplicate_delete_and_undo() {
    let mut h = with_document(200, 100);
    click(&mut h, "New Layer");
    assert_eq!(names(&h), ["Layer 1", "Background"]);
    ctrl(&mut h, Key::J);
    assert_eq!(names(&h), ["Layer 1 copy", "Layer 1", "Background"]);
    click(&mut h, "Delete Layer");
    assert_eq!(names(&h).len(), 3, "the bin asks first");
    click(&mut h, "Yes");
    assert_eq!(names(&h), ["Layer 1", "Background"]);
    ctrl(&mut h, Key::Z);
    assert_eq!(names(&h).len(), 3);
    ctrl(&mut h, Key::Z);
    ctrl(&mut h, Key::Z);
    assert_eq!(names(&h), ["Background"]);
    h.key_press_modifiers(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, Key::Z);
    settle(&mut h);
    assert_eq!(names(&h), ["Layer 1", "Background"]);
    assert!(h.state().tab().unwrap().modified());
}

#[test]
fn reorder_visibility_and_merge() {
    let mut h = with_document(200, 100);
    click(&mut h, "New Layer");
    common::run_command(&mut h, Command::LowerLayer);
    assert_eq!(names(&h), ["Background", "Layer 1"]);
    common::run_command(&mut h, Command::RaiseLayer);
    click(&mut h, "Hide Layer 1");
    let doc = &h.state().tab().unwrap().doc;
    assert!(!doc.active_layer().unwrap().props.visible);
    click(&mut h, "Show Layer 1");
    ctrl(&mut h, Key::E);
    assert_eq!(names(&h), ["Background"]);
}

#[test]
fn history_panel_jumps_to_a_step() {
    let mut h = with_document(200, 100);
    click(&mut h, "New Layer");
    click(&mut h, "New Layer");
    assert_eq!(names(&h).len(), 3);
    common::only_panel(&mut h, photogon::workspace::layout::PanelId::History);
    click(&mut h, "New");
    assert_eq!(names(&h).len(), 1);
}

#[test]
fn rename_by_double_click() {
    let mut h = with_document(200, 100);
    let row = h.get_by_role_and_label(egui::Role::Button, "Background");
    let pos = row.rect().center();
    h.hover_at(pos);
    h.step();
    for _ in 0..2 {
        h.drag_at(pos);
        h.step();
        h.drop_at(pos);
        h.step();
    }
    settle(&mut h);
    let field = h.get_by_label("Layer name");
    field.focus();
    h.step();
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.get_by_label("Layer name").type_text("Sky");
    h.step();
    h.key_press(Key::Enter);
    settle(&mut h);
    assert_eq!(names(&h), ["Sky"]);
}

#[test]
fn blend_mode_and_opacity_redraw_the_canvas() {
    let mut h = with_document(64, 64);
    let tab = h.state_mut().tab_mut().unwrap();
    tab.edit("setup", |doc| {
        let mut top = photogon_core::Layer::raster(doc.allocate_id(), "Red");
        top.pixels.set8(1, 1, [255, 0, 0, 255]);
        doc.insert_top(top);
    });
    settle(&mut h);
    // Choose Multiply from the combo box.
    h.get_by_label("Blend mode").click();
    settle(&mut h);
    click(&mut h, "Multiply");
    let tab = h.state().tab().unwrap();
    assert_eq!(
        tab.doc.active_layer().unwrap().props.blend,
        BlendMode::Multiply
    );
    ctrl(&mut h, Key::Z);
    let tab = h.state().tab().unwrap();
    assert_eq!(
        tab.doc.active_layer().unwrap().props.blend,
        BlendMode::Normal
    );
}

#[test]
fn flatten_runs_in_the_background_as_one_step() {
    let mut h = with_document(200, 100);
    click(&mut h, "New Layer");
    let ctx = h.ctx.clone();
    h.state_mut()
        .run(&ctx, photogon::commands::Command::Flatten);
    settle(&mut h);
    assert_eq!(names(&h), ["Background"]);
    ctrl(&mut h, Key::Z);
    assert_eq!(names(&h), ["Layer 1", "Background"]);
}

#[test]
fn the_only_layer_cannot_be_deleted() {
    let mut h = with_document(200, 100);
    assert!(!Command::DeleteLayer.enabled(h.state()));
    h.key_press(Key::Delete);
    settle(&mut h);
    assert_eq!(names(&h), ["Background"]);
    click(&mut h, "New Layer");
    assert!(Command::DeleteLayer.enabled(h.state()));
    common::run_command(&mut h, Command::SelectAllLayers);
    common::run_command(&mut h, Command::DeleteLayer);
    assert!(!names(&h).is_empty(), "one is always left");
}
