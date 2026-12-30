//! Rulers, guides, the grid and snapping, through the commands, the canvas and
//! the tools.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, run, settle, steps, with_document};
use egui::{Event, pos2};
use egui_kittest::kittest::Queryable;
use photogon::commands::{Command, is_on};
use photogon::tools::Tool;
use photogon_core::doc::{Guide, Orientation};

fn guides(h: &App) -> Vec<Guide> {
    h.state().tab().unwrap().doc.extras.marks.guides.clone()
}

fn add_guide(h: &mut App, guide: Guide) {
    h.state_mut()
        .tab_mut()
        .unwrap()
        .edit("New Guide", |doc| doc.extras.marks.add_guide(guide));
    h.step();
}

/// A drag between two points given in screen coordinates.
fn drag_screen(h: &mut App, a: egui::Pos2, b: egui::Pos2) {
    h.input_mut().events.push(Event::PointerMoved(a));
    h.step();
    common::button(h, a, true);
    h.step();
    for i in 1..=4 {
        let p = a + (b - a) * (i as f32 / 4.0);
        h.input_mut().events.push(Event::PointerMoved(p));
        h.step();
    }
    common::button(h, b, false);
    settle(h);
}

fn rulers_on(h: &mut App) {
    run(h, Command::ViewRulers);
    h.step();
    h.step();
}

#[test]
fn every_switch_flips_and_shows_its_state() {
    let mut h = with_document(100, 100);
    for command in [
        Command::ViewRulers,
        Command::ViewGuides,
        Command::LockGuides,
        Command::ViewGrid,
        Command::SnapOn,
        Command::SnapGuides,
        Command::SnapGrid,
        Command::SnapLayers,
        Command::SnapSlices,
        Command::SnapBounds,
        Command::SmartGuides,
    ] {
        let before = is_on(command, &h.state().settings.guides).unwrap();
        run(&mut h, command);
        let after = is_on(command, &h.state().settings.guides).unwrap();
        assert_ne!(before, after, "{command:?}");
        run(&mut h, command);
        assert_eq!(is_on(command, &h.state().settings.guides), Some(before));
    }
    assert_eq!(is_on(Command::NewGuide, &h.state().settings.guides), None);
}

#[test]
fn the_rulers_take_room_from_the_picture_area() {
    let mut h = with_document(200, 150);
    let before = h.state().tab().unwrap().view.area;
    rulers_on(&mut h);
    let after = h.state().tab().unwrap().view.area;
    assert!(
        (after.left() - before.left() - 18.0).abs() < 0.5,
        "{before:?} {after:?}"
    );
    assert!((after.top() - before.top() - 18.0).abs() < 0.5);
    run(&mut h, Command::ViewRulers);
    h.step();
    assert!((h.state().tab().unwrap().view.area.left() - before.left()).abs() < 0.5);
}

/// The rulers must paint only their own strips, never over the picture.
#[test]
fn the_rulers_do_not_paint_over_the_picture() {
    let mut h = with_document(200, 150);
    rulers_on(&mut h);
    let area = h.state().tab().unwrap().view.area;
    let middle = area.center();
    let covered = h.output().shapes.iter().any(|clipped| {
        matches!(&clipped.shape, egui::Shape::Rect(r)
            if r.fill == photogon::theme::panel() && r.rect.contains(middle))
    });
    assert!(!covered, "a ruler fill covers the middle of the picture");
}

#[test]
fn dragging_out_of_the_top_ruler_makes_a_horizontal_guide_that_undo_removes() {
    let mut h = with_document(200, 150);
    rulers_on(&mut h);
    let area = h.state().tab().unwrap().view.area;
    let x = area.center().x;
    let from = pos2(x, area.top() - 9.0);
    let to = common::screen(&h, 100.0, 60.0);
    let before = steps(&h);
    drag_screen(&mut h, from, pos2(x, to.y));
    let g = guides(&h);
    assert_eq!(g.len(), 1, "{g:?}");
    assert_eq!(g[0].orientation, Orientation::Horizontal);
    assert!((g[0].at - 60.0).abs() <= 1.0, "{}", g[0].at);
    assert_eq!(steps(&h), before + 1);
    run(&mut h, Command::Undo);
    assert!(guides(&h).is_empty());
    run(&mut h, Command::Redo);
    assert_eq!(guides(&h).len(), 1);
}

#[test]
fn dragging_out_of_the_left_ruler_makes_a_vertical_guide() {
    let mut h = with_document(200, 150);
    rulers_on(&mut h);
    let area = h.state().tab().unwrap().view.area;
    let y = area.center().y;
    let to = common::screen(&h, 70.0, 0.0);
    drag_screen(&mut h, pos2(area.left() - 9.0, y), pos2(to.x, y));
    let g = guides(&h);
    assert_eq!(g.len(), 1);
    assert_eq!(g[0].orientation, Orientation::Vertical);
    assert!((g[0].at - 70.0).abs() <= 1.0);
}

#[test]
fn letting_go_over_the_ruler_makes_no_guide() {
    let mut h = with_document(200, 150);
    rulers_on(&mut h);
    let area = h.state().tab().unwrap().view.area;
    let a = pos2(area.center().x, area.top() - 9.0);
    drag_screen(&mut h, a, pos2(area.center().x, area.top() - 3.0));
    assert!(guides(&h).is_empty());
}

#[test]
fn the_move_tool_moves_a_guide_and_dropping_it_on_the_ruler_deletes_it() {
    let mut h = with_document(200, 150);
    rulers_on(&mut h);
    add_guide(&mut h, Guide::vertical(100.0));
    choose(&mut h, Tool::Move);
    let before = steps(&h);
    let from = common::screen(&h, 100.0, 70.0);
    let to = common::screen(&h, 120.0, 70.0);
    drag_screen(&mut h, from, to);
    assert_eq!(guides(&h), vec![Guide::vertical(120.0)]);
    assert_eq!(steps(&h), before + 1, "one step for the whole drag");
    // Back out over the left ruler.
    let area = h.state().tab().unwrap().view.area;
    let at = common::screen(&h, 120.0, 70.0);
    drag_screen(&mut h, at, pos2(area.left() - 9.0, at.y));
    assert!(guides(&h).is_empty());
}

#[test]
fn locked_guides_stay_where_they_are() {
    let mut h = with_document(200, 150);
    add_guide(&mut h, Guide::vertical(100.0));
    run(&mut h, Command::LockGuides);
    choose(&mut h, Tool::Move);
    let from = common::screen(&h, 100.0, 70.0);
    let to = common::screen(&h, 130.0, 70.0);
    drag_screen(&mut h, from, to);
    assert_eq!(guides(&h), vec![Guide::vertical(100.0)]);
}

#[test]
fn clear_guides_is_one_step_and_greyed_out_when_there_are_none() {
    let mut h = with_document(200, 150);
    assert!(!Command::ClearGuides.enabled(h.state()));
    add_guide(&mut h, Guide::vertical(10.0));
    add_guide(&mut h, Guide::horizontal(20.0));
    assert!(Command::ClearGuides.enabled(h.state()));
    let before = steps(&h);
    run(&mut h, Command::ClearGuides);
    assert!(guides(&h).is_empty());
    assert_eq!(steps(&h), before + 1);
    run(&mut h, Command::Undo);
    assert_eq!(guides(&h).len(), 2);
}

#[test]
fn new_guide_takes_a_position_in_the_ruler_unit() {
    let mut h = with_document(200, 150);
    run(&mut h, Command::NewGuide);
    assert!(h.state().dialog.is_some());
    h.get_by_label("Horizontal").click();
    settle(&mut h);
    h.get_by_label("OK").click();
    settle(&mut h);
    // The position field starts at half the width (100 pixels).
    let g = guides(&h);
    assert_eq!(g, vec![Guide::horizontal(100.0)]);
}
