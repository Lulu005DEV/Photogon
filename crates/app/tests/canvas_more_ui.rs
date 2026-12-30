//! What the canvas shows of a big picture, its scroll bars, and new tabs.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, frames, harness, run, settle, with_document};
use egui::PointerButton;
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon_core::Document;

fn zoom(h: &mut App, zoom: f32) {
    h.state_mut().tab_mut().unwrap().view.zoom = zoom;
    settle(h);
}

#[test]
fn a_big_picture_is_kept_only_as_finely_as_it_is_seen() {
    let mut h = with_document(6000, 4000);
    zoom(&mut h, 0.2);
    let tab = h.state().tab().unwrap();
    let whole = 24 * 16;
    assert_eq!(tab.cache.tile_count(), whole, "every tile can be shown");
    let small = tab.cache.pixels();
    assert!(small <= 6000 * 4000 / 5, "{small} pixels are kept");
    zoom(&mut h, 1.0);
    let tab = h.state().tab().unwrap();
    assert_eq!(tab.view.look().level, 0, "sharp where it is seen");
    assert!(tab.cache.pixels() < 6000 * 4000 / 3);
}

#[test]
fn the_scroll_bar_moves_the_picture() {
    let mut h = with_document(3000, 3000);
    zoom(&mut h, 1.0);
    let area = h.state().tab().unwrap().view.area;
    let before = h.state().tab().unwrap().view.center;
    let bar = egui::pos2(area.center().x, area.bottom() - 5.0);
    common::mouse::hold_drag(
        &mut h,
        bar,
        bar + egui::vec2(60.0, 0.0),
        PointerButton::Primary,
        egui::Modifiers::NONE,
    );
    common::mouse::let_go(&mut h, bar + egui::vec2(60.0, 0.0), PointerButton::Primary);
    let after = h.state().tab().unwrap().view.center;
    assert!(after.x > before.x + 100.0, "{before:?} to {after:?}");
    assert!((after.y - before.y).abs() < 1.0);
}

#[test]
fn new_pictures_are_numbered_in_order_and_files_keep_theirs() {
    let mut h = harness();
    for _ in 0..2 {
        h.state_mut().new_untitled(Document::new(10, 10, None));
    }
    // Three files asked for together, finished in another order.
    for (order, name) in [(3, "c.png"), (1, "a.png"), (2, "b.png")] {
        let tab = (Document::new(10, 10, None), name.to_owned(), None);
        h.state_mut().add_tab_in_order(tab, order);
    }
    frames(&mut h);
    let names: Vec<_> = h.state().tabs.iter().map(|t| t.name.clone()).collect();
    assert_eq!(
        names,
        ["Untitled-1", "Untitled-2", "a.png", "b.png", "c.png"]
    );
    assert_eq!(h.state().tab().unwrap().name, "c.png");
}

#[test]
fn redo_is_ctrl_shift_z_and_ctrl_y_shows_proof_colors() {
    let mut h = with_document(20, 20);
    run(&mut h, Command::NewLayer);
    run(&mut h, Command::Undo);
    let layers = |h: &App| h.state().tab().unwrap().doc.rows().len();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Y);
    settle(&mut h);
    assert_eq!(layers(&h), 1, "Ctrl+Y is not Redo");
    assert!(h.state().tab().unwrap().proof.proof_colours);
    let both = egui::Modifiers::COMMAND | egui::Modifiers::SHIFT;
    h.key_press_modifiers(both, egui::Key::Z);
    settle(&mut h);
    assert_eq!(layers(&h), 2);
}

#[test]
fn hidden_panels_come_out_at_the_edge_and_the_picture_stays_still() {
    let mut h = with_document(300, 200);
    run(&mut h, Command::ScreenFull);
    frames(&mut h);
    let width = h.ctx.content_rect().width();
    let spot = |h: &App| common::screen(h, 150.0, 100.0);
    let before = spot(&h);
    assert!(h.query_by_label("Opacity:").is_none());
    common::mouse::move_to(&mut h, egui::pos2(width - 1.0, 400.0));
    frames(&mut h);
    assert!(h.query_by_label("Opacity:").is_some(), "the panels are out");
    assert!(spot(&h).distance(before) < 1.0, "{before:?} {:?}", spot(&h));
    common::mouse::move_to(&mut h, egui::pos2(width / 2.0, 400.0));
    frames(&mut h);
    assert!(h.query_by_label("Opacity:").is_none(), "and away again");
    assert!(spot(&h).distance(before) < 1.0);
}
