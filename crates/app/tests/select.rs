//! Selection tools, clipboard and select commands through the UI.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, drag, pixel, settle, with_document};
use egui::{Key, Modifiers};
use photogon::commands::Command;
use photogon::tools::Tool;
use photogon_core::IRect;

fn selected(h: &App) -> Option<IRect> {
    photogon_core::select::bounds(&h.state().tab().unwrap().doc)
}

fn run(h: &mut App, command: Command) {
    let ctx = h.ctx.clone();
    h.state_mut().run(&ctx, command);
    settle(h);
}

fn click(h: &mut App, x: f32, y: f32) {
    drag(h, (x, y), (x, y));
}

#[test]
fn marquee_selects_and_limits_painting() {
    let mut h = with_document(200, 200);
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (20.0, 30.0), (100.0, 90.0));
    assert_eq!(selected(&h), Some(IRect::new(20, 30, 80, 60)));
    choose(&mut h, Tool::Brush);
    drag(&mut h, (0.0, 60.0), (190.0, 60.0));
    assert_eq!(pixel(&h, 60, 60), [0, 0, 0, 255]);
    assert_eq!(pixel(&h, 150, 60), [255; 4], "outside stays untouched");
    run(&mut h, Command::Deselect);
    assert_eq!(selected(&h), None);
}

#[test]
fn ellipse_lasso_and_polygon_make_selections() {
    let mut h = with_document(200, 200);
    choose(&mut h, Tool::EllipseSelect);
    drag(&mut h, (10.0, 10.0), (90.0, 90.0));
    assert_eq!(selected(&h), Some(IRect::new(10, 10, 80, 80)));

    choose(&mut h, Tool::Lasso);
    drag(&mut h, (100.0, 100.0), (180.0, 180.0));
    // A straight drag encloses no area, so the old selection is replaced.
    choose(&mut h, Tool::PolyLasso);
    for (x, y) in [(100.0, 20.0), (180.0, 20.0), (180.0, 80.0)] {
        click(&mut h, x, y);
        for _ in 0..30 {
            h.step();
        }
    }
    h.key_press(Key::Enter);
    settle(&mut h);
    assert_eq!(selected(&h), Some(IRect::new(100, 20, 80, 60)));
}

#[test]
fn wand_copy_paste_and_invert() {
    let mut h = with_document(100, 100);
    choose(&mut h, Tool::Wand);
    click(&mut h, 50.0, 50.0);
    assert_eq!(selected(&h), Some(IRect::new(0, 0, 100, 100)));
    h.key_press_modifiers(Modifiers::COMMAND, Key::C);
    settle(&mut h);
    h.key_press_modifiers(Modifiers::COMMAND, Key::V);
    settle(&mut h);
    assert_eq!(h.state().tab().unwrap().doc.rows().len(), 2);
    run(&mut h, Command::SelectAll);
    run(&mut h, Command::InvertSelection);
    assert_eq!(selected(&h), None);
}

#[test]
fn delete_clears_and_feather_dialog_applies() {
    let mut h = with_document(100, 100);
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (25.0, 25.0), (75.0, 75.0));
    h.key_press(Key::Delete);
    settle(&mut h);
    assert_eq!(pixel(&h, 50, 50)[3], 0);
    run(&mut h, Command::Feather);
    use egui_kittest::kittest::Queryable;
    h.get_by_label("OK").click();
    settle(&mut h);
    assert!(selected(&h).unwrap().w > 50, "feathering spreads outwards");
}

#[test]
fn ctrl_j_on_an_empty_selection_says_so() {
    let mut h = with_document(100, 100);
    run(&mut h, Command::NewLayer);
    run(&mut h, Command::SelectAll);
    let layers = h.state().tab().unwrap().doc.rows().len();
    run(&mut h, Command::LayerViaCopy);
    assert_eq!(h.state().tab().unwrap().doc.rows().len(), layers);
    assert_eq!(h.state().status, "There are no pixels to copy here.");
}
