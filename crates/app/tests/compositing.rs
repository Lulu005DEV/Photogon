//! Masks, adjustment layers, groups and styles through the UI.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, drag, pixel, settle, with_document};
use egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::tools::Tool;
use photogon_core::LayerKind;

const BLACK: [u8; 4] = [0, 0, 0, 255];
const WHITE: [u8; 4] = [255; 4];

fn run(h: &mut App, command: Command) {
    let ctx = h.ctx.clone();
    h.state_mut().run(&ctx, command);
    settle(h);
}

fn press(h: &mut App, label: &str) {
    h.get_by_label(label).click();
    settle(h);
}

/// A white background with a black square on its own layer.
fn square() -> App {
    let mut h = with_document(200, 200);
    run(&mut h, Command::NewLayer);
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (40.0, 40.0), (160.0, 160.0));
    run(&mut h, Command::FillForeground);
    run(&mut h, Command::Deselect);
    assert_eq!(pixel(&h, 100, 100), BLACK);
    h
}

#[test]
fn painting_a_mask_hides_pixels_without_losing_them() {
    let mut h = square();
    press(&mut h, "Add Layer Mask");
    assert!(h.state().tab().unwrap().mask_target().is_some());
    choose(&mut h, Tool::Brush);
    drag(&mut h, (60.0, 100.0), (140.0, 100.0));
    assert_eq!(pixel(&h, 100, 100), WHITE, "black paint hides");
    assert_eq!(pixel(&h, 100, 50), BLACK);
    // Filters and adjustments work on the mask while it is the target (0.2).
    assert!(Command::GaussianBlur.enabled(h.state()));

    run(&mut h, Command::MaskToggle);
    assert_eq!(pixel(&h, 100, 100), BLACK, "mask switched off");
    run(&mut h, Command::MaskToggle);

    // Ctrl+I inverts the mask while it is the target.
    h.key_press_modifiers(Modifiers::COMMAND, Key::I);
    settle(&mut h);
    assert_eq!(pixel(&h, 100, 100), BLACK);
    assert_eq!(pixel(&h, 100, 50), WHITE);

    // Clicking the layer thumbnail goes back to painting pixels.
    press(&mut h, "Edit pixels of Layer 1");
    assert!(h.state().tab().unwrap().mask_target().is_none());
    // With the mask chosen, its settings are at the top of Properties.
    press(&mut h, "Edit mask of Layer 1");
    press(&mut h, "Delete mask");
    assert_eq!(pixel(&h, 100, 50), BLACK);
}

#[test]
fn adjustment_layers_are_editable_and_removable() {
    let mut h = square();
    h.state_mut().new_adjustment_layer(Command::Threshold);
    settle(&mut h);
    let kind = |h: &App| {
        let doc = &h.state().tab().unwrap().doc;
        doc.active_layer().unwrap().props.kind.clone()
    };
    assert!(matches!(kind(&h), LayerKind::Adjustment(_)));
    h.state_mut().new_adjustment_layer(Command::Invert);
    settle(&mut h);
    assert_eq!(pixel(&h, 100, 100), WHITE);
    assert_eq!(pixel(&h, 10, 10), BLACK);
    run(&mut h, Command::DeleteLayer);
    assert_eq!(pixel(&h, 100, 100), BLACK);
}

#[test]
fn groups_clipping_and_styles_from_shortcuts() {
    let mut h = square();
    let layers = |h: &App| h.state().tab().unwrap().doc.rows().len();
    h.key_press_modifiers(Modifiers::COMMAND, Key::G);
    settle(&mut h);
    assert_eq!(layers(&h), 2, "a new group is closed");
    assert!(Command::UngroupLayers.enabled(h.state()));
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::G);
    settle(&mut h);
    assert_eq!(layers(&h), 2);

    // The menu entry opens Layer Style with the effect on, as in Photoshop.
    run(&mut h, Command::StyleStroke);
    settle(&mut h);
    assert_eq!(pixel(&h, 38, 100), BLACK, "stroke outside the square");
    press(&mut h, "OK");
    assert_eq!(pixel(&h, 38, 100), BLACK);
    run(&mut h, Command::ClearStyle);
    assert_eq!(pixel(&h, 38, 100), WHITE);

    run(&mut h, Command::ToggleClipping);
    let doc = &h.state().tab().unwrap().doc;
    assert!(doc.active_layer().unwrap().props.clipped);
}

#[test]
fn a_selection_becomes_a_mask() {
    let mut h = square();
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (0.0, 0.0), (100.0, 200.0));
    run(&mut h, Command::MaskRevealSelection);
    assert_eq!(pixel(&h, 70, 100), BLACK);
    assert_eq!(pixel(&h, 130, 100), WHITE);
    assert!(h.state().tab().unwrap().doc.selection.is_none());
    run(&mut h, Command::Undo);
    assert_eq!(pixel(&h, 130, 100), BLACK);
}
