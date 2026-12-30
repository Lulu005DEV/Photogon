//! Single Row and Column marquees, fixed ratio and size, and the Magnetic Lasso.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, drag, run_command, settle, with_document};
use egui::Key;
use photogon::commands::Command;
use photogon::tools::Tool;
use photogon::tools::pick::MarqueeStyle;
use photogon_core::select;

fn selected(h: &App, x: i32, y: i32) -> u8 {
    let doc = &h.state().tab().unwrap().doc;
    doc.selection.as_ref().map_or(0, |s| s.get(x, y))
}

fn bounds(h: &App) -> Option<(i32, i32, i32, i32)> {
    let doc = &h.state().tab().unwrap().doc;
    select::bounds(doc).map(|r| (r.x, r.y, r.w, r.h))
}

/// A white picture with a black square (60 to 140) on its own layer.
fn square() -> App {
    let mut h = with_document(200, 200);
    run_command(&mut h, Command::NewLayer);
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (60.0, 60.0), (140.0, 140.0));
    run_command(&mut h, Command::FillForeground);
    run_command(&mut h, Command::Deselect);
    h
}

#[test]
fn single_row_and_column_select_one_pixel_wide_lines() {
    let mut h = with_document(200, 120);
    choose(&mut h, Tool::SingleRow);
    drag(&mut h, (50.5, 40.5), (50.5, 40.5));
    assert_eq!(bounds(&h), Some((0, 40, 200, 1)));
    choose(&mut h, Tool::SingleColumn);
    drag(&mut h, (70.5, 30.5), (70.5, 30.5));
    assert_eq!(bounds(&h), Some((70, 0, 1, 120)));
}

#[test]
fn single_row_adds_with_the_add_mode() {
    let mut h = with_document(100, 100);
    // Under a selection the task bar lies over so small a picture.
    h.state_mut().settings.look.task_bar = false;
    choose(&mut h, Tool::SingleRow);
    drag(&mut h, (10.5, 20.5), (10.5, 20.5));
    h.state_mut().tools.options.select_op = select::SelectOp::Add;
    drag(&mut h, (10.5, 60.5), (10.5, 60.5));
    assert_eq!((selected(&h, 5, 20), selected(&h, 5, 60)), (255, 255));
    assert_eq!(selected(&h, 5, 40), 0);
}

#[test]
fn fixed_size_places_a_rectangle_of_exactly_that_size() {
    let mut h = with_document(200, 200);
    {
        let pick = &mut h.state_mut().tools.options.pick;
        pick.marquee = MarqueeStyle::FixedSize;
        pick.fixed_size = (30, 20);
    }
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (50.0, 60.0), (50.0, 60.0));
    assert_eq!(bounds(&h), Some((50, 60, 30, 20)));
}

#[test]
fn fixed_ratio_keeps_the_shape_of_the_drag() {
    let mut h = with_document(300, 200);
    {
        let pick = &mut h.state_mut().tools.options.pick;
        pick.marquee = MarqueeStyle::FixedRatio;
        pick.ratio = (2.0, 1.0);
    }
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (20.0, 20.0), (100.0, 90.0));
    let (x, y, w, hgt) = bounds(&h).unwrap();
    assert_eq!((x, y), (20, 20));
    assert!((w - 2 * hgt).abs() <= 1, "{w} x {hgt}");
}

#[test]
fn magnetic_lasso_follows_the_edges_of_a_square() {
    let mut h = square();
    choose(&mut h, Tool::MagneticLasso);
    // Corners picked loosely, a few pixels outside the square.
    for corner in [(56.0, 56.0), (144.0, 56.0), (144.0, 144.0), (56.0, 144.0)] {
        drag(&mut h, corner, corner);
    }
    h.key_press(Key::Enter);
    settle(&mut h);
    assert_eq!(selected(&h, 100, 100), 255, "inside");
    assert_eq!(selected(&h, 20, 20), 0, "outside");
    let (x, y, w, hgt) = bounds(&h).unwrap();
    assert!((x - 60).abs() <= 3 && (y - 60).abs() <= 3, "{x},{y}");
    assert!((w - 80).abs() <= 6 && (hgt - 80).abs() <= 6, "{w} x {hgt}");
}

#[test]
fn magnetic_lasso_can_be_cancelled_with_escape() {
    let mut h = square();
    choose(&mut h, Tool::MagneticLasso);
    drag(&mut h, (56.0, 56.0), (56.0, 56.0));
    drag(&mut h, (144.0, 56.0), (144.0, 56.0));
    assert!(h.state().tools.points.len() >= 2);
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(h.state().tools.points.is_empty());
    assert_eq!(bounds(&h), None);
}
