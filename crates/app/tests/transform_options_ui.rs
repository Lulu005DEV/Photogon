//! The reference point, the interpolation choice, several layers at once
//! and moving only the outline of a selection.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, RED, alpha_at, drag, run, settle, steps, with_block};
use egui::Key;
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::tools::Tool;
use photogon_core::transform::Quality;
use photogon_core::{IRect, select};

fn finish(h: &mut App) {
    h.key_press(Key::Enter);
    settle(h);
    assert!(h.state().transform.is_none());
}

/// Free Transform, with the rotate grip dragged from the right of the
/// block round `degrees` about the middle of the block.
fn turn_by(h: &mut App, degrees: f32) {
    let to = (
        80.0 + 80.0 * degrees.to_radians().cos(),
        60.0 + 80.0 * degrees.to_radians().sin(),
    );
    drag(h, (160.0, 60.0), to);
}

#[test]
fn turning_keeps_the_reference_point_still() {
    let mut h = with_block();
    run(&mut h, Command::FreeTransform);
    h.get_by_label("Reference point: top left").click();
    settle(&mut h);
    assert_eq!(
        h.state().transform.as_ref().unwrap().pivot,
        egui::vec2(-1.0, -1.0)
    );
    // A quarter turn clockwise about the top left corner (40, 30): the
    // block swings to the left of that corner.
    drag(&mut h, (160.0, 30.0), (40.0, 150.0));
    finish(&mut h);
    assert_eq!(alpha_at(&h, 20, 60), 255);
    assert_eq!(alpha_at(&h, 100, 60), 0);
    assert_eq!(steps(&h), 1);
}

#[test]
fn turning_about_the_middle_is_the_default() {
    let mut h = with_block();
    run(&mut h, Command::FreeTransform);
    drag(&mut h, (160.0, 60.0), (80.0, 140.0));
    finish(&mut h);
    // About (80, 60) the 80 × 60 block ends up 60 wide and 80 tall.
    assert_eq!(alpha_at(&h, 80, 25), 255);
    assert_eq!(alpha_at(&h, 20, 60), 0);
}

fn partial_pixels(h: &App) -> usize {
    let layer = h.state().tab().unwrap().doc.active_layer().unwrap();
    let b = layer.pixel_bounds();
    let mut count = 0;
    for y in b.y..b.bottom() {
        for x in b.x..b.right() {
            let a = layer.pixels.get8(x, y)[3];
            count += usize::from(a != 0 && a != 255);
        }
    }
    count
}

#[test]
fn the_interpolation_choice_decides_how_edges_are_resampled() {
    let mut smooth = with_block();
    run(&mut smooth, Command::FreeTransform);
    turn_by(&mut smooth, 20.0);
    finish(&mut smooth);
    assert!(partial_pixels(&smooth) > 20, "bilinear softens the edge");

    let mut hard = with_block();
    run(&mut hard, Command::FreeTransform);
    hard.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Interpolation")
        .click();
    settle(&mut hard);
    settle(&mut hard);
    hard.get_by_label("Nearest Neighbor").click();
    settle(&mut hard);
    assert_eq!(
        hard.state().transform.as_ref().unwrap().method,
        Quality::Nearest
    );
    turn_by(&mut hard, 20.0);
    finish(&mut hard);
    assert_eq!(
        partial_pixels(&hard),
        0,
        "nearest neighbor keeps hard edges"
    );
}

#[test]
fn picked_layers_transform_together() {
    let mut h = with_block();
    run(&mut h, Command::NewLayer);
    let before = steps(&h);
    let tab = h.state_mut().tab_mut().unwrap();
    tab.doc
        .active_layer_mut()
        .unwrap()
        .write_canvas8(IRect::new(140, 100, 30, 30), &vec![RED; 900]);
    let both = tab.doc.rows().iter().map(|r| r.id).collect::<Vec<_>>();
    tab.chosen = both;
    run(&mut h, Command::FreeTransform);
    drag(&mut h, (60.0, 60.0), (60.0, 80.0));
    finish(&mut h);
    assert_eq!(
        alpha_at(&h, 60, 105),
        255,
        "the first block moved down by 20"
    );
    assert_eq!(alpha_at(&h, 60, 40), 0);
    assert_eq!(alpha_at(&h, 150, 125), 255, "so did the second");
    assert_eq!(steps(&h), before + 1);
}

#[test]
fn only_the_outline_of_a_selection_moves() {
    let mut h = with_block();
    common::choose(&mut h, Tool::RectSelect);
    drag(&mut h, (30.0, 20.0), (100.0, 100.0));
    let before = select::bounds(&h.state().tab().unwrap().doc).unwrap();
    run(&mut h, Command::TransformSelectionHandles);
    drag(&mut h, (45.0, 40.0), (75.0, 40.0));
    finish(&mut h);
    let after = select::bounds(&h.state().tab().unwrap().doc).unwrap();
    assert_eq!(after.x, before.x + 30);
    assert_eq!(after.w, before.w);
    assert_eq!(
        alpha_at(&h, 60, 60),
        255,
        "the pixels stayed where they were"
    );
    assert_eq!(steps(&h), 2, "selecting, then moving the outline");
    run(&mut h, Command::Undo);
    assert_eq!(
        select::bounds(&h.state().tab().unwrap().doc).unwrap(),
        before
    );
}
