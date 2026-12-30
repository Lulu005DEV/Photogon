//! Quick Mask on pictures larger than one 256-pixel tile. Before 0.3 only the
//! tiles the brush touched ended up selected.

#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use common::{App, alpha_at, choose, drag, run_command, with_document};
use photogon::commands::Command;
use photogon::tools::Tool;
use photogon_core::select;

fn selected(h: &App, x: i32, y: i32) -> u8 {
    let doc = &h.state().tab().unwrap().doc;
    doc.selection.as_ref().map_or(0, |s| s.get(x, y))
}

/// Paints a black stroke in Quick Mask with nothing selected, then leaves it.
fn stroke_in_quick_mask(h: &mut App) {
    run_command(h, Command::QuickMask);
    h.state_mut().tools.options.brush.size = 30.0;
    choose(h, Tool::Brush);
    drag(h, (60.0, 100.0), (140.0, 100.0));
    run_command(h, Command::QuickMask);
}

#[test]
fn leaving_quick_mask_selects_the_whole_picture_but_the_stroke() {
    let mut h = with_document(800, 600);
    stroke_in_quick_mask(&mut h);
    let doc = &h.state().tab().unwrap().doc;
    assert_eq!(select::bounds(doc), Some(doc.canvas()));
    // A far tile is selected, the stroke is not, and nothing outside the canvas is.
    assert_eq!(selected(&h, 700, 500), 255);
    assert_eq!(selected(&h, 100, 100), 0);
    assert_eq!(selected(&h, 900, 700), 0);
}

#[test]
fn delete_after_quick_mask_clears_everything_but_the_stroke() {
    let mut h = with_document(800, 600);
    stroke_in_quick_mask(&mut h);
    run_command(&mut h, Command::Clear);
    assert_eq!(alpha_at(&h, 700, 500), 0);
    assert_eq!(alpha_at(&h, 400, 300), 0);
    assert_eq!(alpha_at(&h, 100, 100), 255);
}

#[test]
fn the_marching_ants_go_round_the_whole_picture() {
    let mut h = with_document(800, 600);
    stroke_in_quick_mask(&mut h);
    let doc = &h.state().tab().unwrap().doc;
    let edges = select::outline(doc.selection.as_ref().unwrap());
    // The canvas edge is part of the outline: a run along the bottom row and
    // one down the right-hand side.
    assert!(edges.iter().any(|[a, b]| a.1 == 600 && b.1 == 600));
    assert!(edges.iter().any(|[a, b]| a.0 == 800 && b.0 == 800));
}

#[test]
fn painting_white_outside_a_selection_adds_to_it_on_a_big_picture() {
    let mut h = with_document(800, 600);
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (50.0, 50.0), (150.0, 150.0));
    run_command(&mut h, Command::QuickMask);
    h.state_mut().tools.options.brush.size = 30.0;
    h.state_mut().foreground = [255; 4];
    choose(&mut h, Tool::Brush);
    drag(&mut h, (600.0, 450.0), (700.0, 450.0));
    run_command(&mut h, Command::QuickMask);
    assert_eq!(selected(&h, 100, 100), 255);
    assert_eq!(selected(&h, 650, 450), 255);
    // Untouched far pixels stay unselected.
    assert_eq!(selected(&h, 400, 300), 0);
    let doc = &h.state().tab().unwrap().doc;
    let bounds = select::bounds(doc).unwrap();
    assert!(bounds.x <= 50 && bounds.right() >= 700);
}
