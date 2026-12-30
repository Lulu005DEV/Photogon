//! Color boxes in dialogs and panels, which all open the one Color Picker.

#![allow(clippy::unwrap_used)]

mod common;

use common::mouse::{click_at, move_to};
use common::{
    App, click, frames, only_panel, pixel, run_command, settle, steps, text_layer, type_into,
    with_document,
};
use egui::{Key, PointerButton};
use egui_kittest::kittest::{NodeT, Queryable};
use photogon::commands::Command;
use photogon::dialogs::Dialog;
use photogon::workspace::layout::PanelId;

fn is_open(h: &App) -> bool {
    photogon::color_picker::is_open(&h.ctx)
}

#[test]
fn a_dialogs_own_color_box_opens_it_and_enter_is_the_pickers() {
    let mut h = with_document(640, 420);
    run_command(&mut h, Command::FillDialog);
    if let Some(Dialog::Fill(d)) = &mut h.state_mut().dialog {
        d.contents = photogon::dialogs::FillContents::Colour;
    }
    frames(&mut h);
    click(&mut h, "Fill color");
    frames(&mut h);
    h.get_by_label("Color Picker (Fill color)");
    type_into(&mut h, "Hex code", "00CC66");
    h.key_press(Key::Enter);
    frames(&mut h);
    assert!(!is_open(&h));
    assert!(
        matches!(h.state().dialog, Some(Dialog::Fill(_))),
        "Fill is still open"
    );
    h.key_press(Key::Enter);
    settle(&mut h);
    assert!(h.state().dialog.is_none());
    assert_eq!(pixel(&h, 300, 200), [0, 0xCC, 0x66, 255]);
}

/// The Character panel and the options bar have a box for it each.
fn text_color(h: &mut App, in_bar: bool) {
    let boxes: Vec<_> = h
        .query_all_by_label("Text color")
        .filter(|n| n.accesskit_node().role() == egui::Role::Button)
        .map(|n| n.rect().center())
        .collect();
    let at = boxes.into_iter().find(|p| (p.y < 60.0) == in_bar).unwrap();
    click_at(h, at, PointerButton::Primary);
}

#[test]
fn recoloring_text_through_the_picker_is_one_step_and_cancel_leaves_none() {
    let mut h = with_document(640, 420);
    text_layer(&mut h, (60.0, 120.0), "Color");
    only_panel(&mut h, PanelId::Character);
    let before = steps(&h);
    text_color(&mut h, false);
    frames(&mut h);
    type_into(&mut h, "Hex code", "FF0000");
    type_into(&mut h, "Hex code", "0000FF");
    click(&mut h, "OK");
    settle(&mut h);
    assert_eq!(steps(&h), before + 1);
    let red_or_blue = |h: &App| {
        let doc = &h.state().tab().unwrap().doc;
        let flat = photogon_core::composite::flatten(doc);
        let blue = flat.iter().any(|p| p[2] > 200 && p[0] < 60);
        let red = flat.iter().any(|p| p[0] > 200 && p[2] < 60);
        (red, blue)
    };
    assert_eq!(red_or_blue(&h), (false, true));
    text_color(&mut h, false);
    frames(&mut h);
    type_into(&mut h, "Hex code", "FF0000");
    assert_eq!(red_or_blue(&h), (true, false), "shown while choosing");
    click(&mut h, "Cancel");
    settle(&mut h);
    assert_eq!(steps(&h), before + 1);
    assert_eq!(red_or_blue(&h), (false, true));
}

/// Every color box goes through the one dialog.
#[test]
fn no_panel_or_dialog_uses_a_color_popup_of_its_own() {
    fn look(dir: &std::path::Path, found: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                look(&path, found);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let text = std::fs::read_to_string(&path).unwrap();
                if text.contains("color_edit_button") {
                    found.push(path.display().to_string());
                }
            }
        }
    }
    let mut found = Vec::new();
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    look(&src, &mut found);
    assert!(found.is_empty(), "{found:?}");
}

/// Seen on screen: a dialog that came after the picker's first use lay over
/// it from then on.
#[test]
fn the_picker_lies_over_the_dialog_every_time() {
    let mut h = with_document(640, 420);
    run_command(&mut h, Command::SelectAll);
    // Opened on its own first, so it is known before the dialog is.
    click(&mut h, "Foreground color");
    frames(&mut h);
    click(&mut h, "Cancel");
    frames(&mut h);
    for _ in 0..2 {
        run_command(&mut h, Command::StrokeDialog);
        // A quick click: down and up within one frame.
        let swatch = h.get_by_label("Stroke color").rect().center();
        move_to(&mut h, swatch);
        for pressed in [true, false] {
            common::button(&mut h, swatch, pressed);
        }
        frames(&mut h);
        let ok = h
            .query_all_by_label("OK")
            .map(|n| n.rect().center())
            .max_by(|a, b| a.x.total_cmp(&b.x))
            .unwrap();
        // Back to front, as they are drawn.
        let order: Vec<_> = h.ctx.memory(|m| m.layer_ids().map(|l| l.id).collect());
        let place = |name: &str| order.iter().position(|id| *id == egui::Id::unique(name));
        assert!(place("color-picker") > place("dialog"), "{order:?}");
        click_at(&mut h, ok, PointerButton::Primary);
        assert!(!is_open(&h));
        h.key_press(Key::Escape);
        frames(&mut h);
        assert!(h.state().dialog.is_none());
    }
}

#[test]
fn cancel_while_typing_keeps_the_text_and_its_color() {
    let mut h = with_document(640, 420);
    common::choose(&mut h, photogon::tools::Tool::Text);
    common::drag(&mut h, (60.0, 120.0), (60.0, 120.0));
    h.run_steps(4);
    h.input_mut().events.push(egui::Event::Text("Typed".into()));
    h.run_steps(3);
    text_color(&mut h, true);
    frames(&mut h);
    type_into(&mut h, "Hex code", "FF0000");
    click(&mut h, "Cancel");
    frames(&mut h);
    assert!(h.state().tools.text.is_some(), "still typing");
    let doc = &h.state().tab().unwrap().doc;
    let photogon_core::LayerKind::Text(spec) = &doc.active_layer().unwrap().props.kind else {
        unreachable!("the active layer is not text")
    };
    assert_eq!(spec.text, "Typed");
    let red = photogon_core::composite::flatten(doc)
        .iter()
        .any(|p| p[0] > 200 && p[1] < 60);
    assert!(!red, "the old color is back");
}
