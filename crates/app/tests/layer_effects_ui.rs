//! 0.3 Phase 5: the effects listed under a layer, dragging styles, the short
//! right-click menu and the footer.

#![allow(clippy::unwrap_used)]

mod common;

use common::mouse::{click_at, click_with, double_click, hold_drag, let_go};
use common::{App, frames, only_panel, pixel, run_command, settle, with_document};
use egui::{Modifiers, PointerButton, Rect, Role, pos2, vec2};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::dialogs::{Dialog, EffectKind};
use photogon::workspace::layout::PanelId;
use photogon_core::{IRect, Layer, LayerId};

const RED: [u8; 4] = [200, 0, 0, 255];
const BLACK: [u8; 4] = [0, 0, 0, 255];
const WHITE: [u8; 4] = [255; 4];

/// Two red blocks on layers of their own; "One" has a stroke and a color
/// overlay.
fn picture() -> (App, [LayerId; 2]) {
    let mut h = with_document(640, 420);
    let doc = &mut h.state_mut().tab_mut().unwrap().doc;
    doc.make_bottom_background();
    let ids = [("One", 50), ("Two", 350)].map(|(name, x)| {
        let mut layer = Layer::raster(doc.allocate_id(), name);
        let area = IRect::new(x, 50, 200, 200);
        layer.write_canvas8(area, &vec![RED; area.area()]);
        doc.insert_top(layer)
    });
    only_panel(&mut h, PanelId::Layers);
    settle(&mut h);
    let tab = h.state_mut().tab_mut().unwrap();
    tab.edit("Style", |doc| {
        let fx = &mut doc.layer_mut(ids[0]).unwrap().props.effects;
        EffectKind::Stroke.add_to(fx);
        EffectKind::ColorOverlay.add_to(fx);
        fx.color_overlay[0].color = [0, 0, 200, 255];
    });
    settle(&mut h);
    (h, ids)
}

fn rect(h: &App, label: &str) -> Rect {
    h.get_by_role_and_label(Role::Button, label).rect()
}

fn count(h: &App, id: LayerId) -> usize {
    let doc = &h.state().tab().unwrap().doc;
    doc.layer(id).unwrap().props.effects.count()
}

fn click(h: &mut App, label: &str) {
    let at = rect(h, label).center();
    click_with(h, at, Modifiers::NONE);
}

fn drag(h: &mut App, from: &str, to: &str, keys: Modifiers) {
    let (a, b) = (rect(h, from).center(), rect(h, to).center());
    hold_drag(h, a, b, PointerButton::Primary, keys);
    let_go(h, b, PointerButton::Primary);
}

#[test]
fn a_new_style_lists_its_effects_each_with_a_switch() {
    let (mut h, _) = picture();
    assert_eq!(pixel(&h, 48, 150), BLACK, "the stroke");
    assert_eq!(pixel(&h, 150, 150), [0, 0, 200, 255]);
    click(&mut h, "Hide Stroke of One");
    assert_eq!(pixel(&h, 48, 150), WHITE);
    click(&mut h, "Hide Effects of One");
    assert_eq!(pixel(&h, 150, 150), RED);
    click(&mut h, "Show Effects of One");
    assert_eq!(pixel(&h, 150, 150), [0, 0, 200, 255]);
    assert_eq!(pixel(&h, 48, 150), WHITE, "the stroke kept its own switch");
    click(&mut h, "Hide the effects of One");
    assert!(h.query_by_label("Effects of One").is_none());
}

#[test]
fn double_click_on_an_effect_opens_its_page() {
    let (mut h, _) = picture();
    let at = rect(&h, "Color Overlay of One").center();
    double_click(&mut h, at);
    assert!(matches!(h.state().dialog, Some(Dialog::Style(_))));
    assert!(h.query_all_by_label("Color").count() > 0);
}

#[test]
fn styles_drag_to_other_layers_and_to_the_bin() {
    let (mut h, [one, two]) = picture();
    drag(&mut h, "Style of One", "Row of Two", Modifiers::ALT);
    assert_eq!((count(&h, one), count(&h, two)), (2, 2), "Alt copies");
    run_command(&mut h, Command::Undo);
    drag(&mut h, "Style of One", "Row of Two", Modifiers::NONE);
    assert_eq!((count(&h, one), count(&h, two)), (0, 2), "it moves");
    drag(&mut h, "Stroke of Two", "Row of One", Modifiers::NONE);
    assert_eq!((count(&h, one), count(&h, two)), (1, 1), "one effect");
    drag(&mut h, "Style of Two", "Delete Layer", Modifiers::NONE);
    assert_eq!((count(&h, one), count(&h, two)), (1, 0));
}

#[test]
fn the_footer_has_photoshops_order_and_takes_layers() {
    let (mut h, [_, two]) = picture();
    let row: Vec<f32> = [
        "Link Layers",
        "Add a Layer Style",
        "Add Layer Mask",
        "New Fill or Adjustment Layer",
        "New Group",
        "New Layer",
        "Delete Layer",
    ]
    .iter()
    .map(|name| rect(&h, name).center().x)
    .collect();
    assert!(row.windows(2).all(|p| p[0] < p[1]), "{row:?}");
    for gone in ["Duplicate Layer", "Bring Forward", "Send Backward"] {
        assert!(h.query_by_label(gone).is_none(), "{gone}");
    }
    let layers = |h: &App| h.state().tab().unwrap().doc.layer_count();
    let before = layers(&h);
    drag(&mut h, "Row of Two", "New Layer", Modifiers::NONE);
    assert_eq!(layers(&h), before + 1);
    assert!(h.query_by_label("Two copy").is_some());
    drag(&mut h, "Row of Two copy", "Delete Layer", Modifiers::NONE);
    assert_eq!(layers(&h), before);
    drag(&mut h, "Row of Two", "New Group", Modifiers::NONE);
    let doc = &h.state().tab().unwrap().doc;
    assert!(doc.parent_of(two).is_some());
}

#[test]
fn modifier_keys_on_new_layer_and_the_bin() {
    let (mut h, [one, two]) = picture();
    h.state_mut().tab_mut().unwrap().doc.active = Some(two);
    settle(&mut h);
    let new = rect(&h, "New Layer").center();
    click_with(&mut h, new, Modifiers::COMMAND);
    let root = |h: &App| h.state().tab().unwrap().doc.root().to_vec();
    let made = h.state().tab().unwrap().doc.active.unwrap();
    assert_eq!(root(&h)[1..], [one, made, two], "below the active layer");
    let bin = rect(&h, "Delete Layer").center();
    click_with(&mut h, bin, Modifiers::ALT);
    assert_eq!(root(&h)[1..], [one, two], "Alt does not ask");
    click_with(&mut h, new, Modifiers::ALT);
    assert!(matches!(h.state().dialog, Some(Dialog::NewLayer(_))));
    h.get_by_label("Cancel").click();
    settle(&mut h);
    // "Don't show again" is kept.
    click_with(&mut h, bin, Modifiers::NONE);
    h.get_by_label("Don't show again").click();
    settle(&mut h);
    h.get_by_label("Yes").click();
    settle(&mut h);
    assert!(!h.state().settings.panels.ask_before_bin);
    let left = root(&h).len();
    click_with(&mut h, bin, Modifiers::NONE);
    assert_eq!(root(&h).len(), left - 1);
}

#[test]
fn the_right_click_menu_is_short_and_stays_on_a_small_screen() {
    let (mut h, [_, two]) = picture();
    let tab = h.state_mut().tab_mut().unwrap();
    tab.doc.active = Some(two);
    settle(&mut h);
    let at = rect(&h, "Row of One").center();
    click_at(&mut h, at, PointerButton::Secondary);
    let active = h.state().tab().unwrap().doc.active;
    assert_ne!(active, Some(two), "it picks the layer first");
    for name in ["Blending Options…", "Merge Down", "Red", "Copy Layer Style"] {
        // An entry's label ends with its shortcut.
        assert!(h.query_by_label_contains(name).is_some(), "{name}");
    }
    for name in ["Apply Layer Mask", "Rasterize Layer", "Combine Shapes"] {
        assert!(h.query_by_label(name).is_none(), "{name}");
    }
    h.key_press(egui::Key::Escape);
    frames(&mut h);
    h.set_size(vec2(1024.0, 420.0));
    frames(&mut h);
    let row = rect(&h, "Row of One");
    let at = pos2(row.center().x, row.center().y);
    click_at(&mut h, at, PointerButton::Secondary);
    let first = rect(&h, "Blending Options…");
    assert!(first.top() >= 0.0 && first.right() <= 1024.0, "{first:?}");
}
