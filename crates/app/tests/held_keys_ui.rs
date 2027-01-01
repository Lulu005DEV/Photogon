//! H held down for the whole picture, and Caps Lock for a crosshair.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, button, choose, pixel, run, screen, settle, with_document};
use egui::{Event, Key, Modifiers, Pos2, Shape};
use photogon::canvas::view::View;
use photogon::commands::Command;
use photogon::settings::view::PaintCursor;
use photogon::tools::Tool;

fn view(h: &App) -> View {
    h.state().tab().unwrap().view
}

fn key(h: &mut App, key: Key, pressed: bool) {
    h.input_mut().events.push(Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    h.step();
}

fn point(h: &mut App, at: Pos2) {
    h.input_mut().events.push(Event::PointerMoved(at));
    h.step();
}

#[test]
fn h_held_shows_the_whole_picture_and_goes_where_the_frame_is() {
    let mut h = with_document(4000, 3000);
    h.state_mut().settings.view.animated_zoom = false;
    run(&mut h, Command::ZoomActual);
    choose(&mut h, Tool::Brush);
    let before = view(&h);
    assert_eq!(before.zoom, 1.0);

    key(&mut h, Key::H, true);
    assert_eq!(h.state().tools.current, Tool::Hand);
    let middle = before.area.center();
    point(&mut h, middle);
    button(&mut h, middle, true);
    h.step();
    let above = view(&h);
    for corner in [(0.0, 0.0), (4000.0, 3000.0)] {
        let at = screen(&h, corner.0, corner.1);
        assert!(above.area.contains(at), "{corner:?} is at {at:?}");
    }
    // The frame is as big as what the window showed at 100%.
    let corner = screen(&h, 500.0, 700.0);
    point(&mut h, corner);
    let frame = before.area.size() * above.zoom;
    let drawn = h.output().shapes.iter().any(|s| {
        matches!(&s.shape, Shape::Rect(r)
            if (r.rect.size() - frame).length() < 0.5 && r.rect.center().distance(corner) < 0.5)
    });
    assert!(drawn, "the frame is round the pointer");

    button(&mut h, corner, false);
    h.step();
    let after = view(&h);
    assert_eq!((after.zoom, after.birds_eye), (1.0, None));
    assert!(after.center.distance(egui::pos2(500.0, 700.0)) < 8.0);
    key(&mut h, Key::H, false);
    h.step();
    assert_eq!(h.state().tools.current, Tool::Brush, "H only lent the Hand");
    let steps = h.state().tab().unwrap().history.applied();
    assert_eq!(steps, 0, "nothing was painted");
}

#[test]
fn letting_go_of_h_first_changes_nothing_until_the_button_is_up() {
    let mut h = with_document(4000, 3000);
    h.state_mut().settings.view.animated_zoom = true;
    run(&mut h, Command::ZoomActual);
    choose(&mut h, Tool::Brush);
    key(&mut h, Key::H, true);
    let at = view(&h).area.center();
    point(&mut h, at);
    button(&mut h, at, true);
    h.step();
    key(&mut h, Key::H, false);
    let to = screen(&h, 3000.0, 2000.0);
    point(&mut h, to);
    assert!(view(&h).birds_eye.is_some());
    button(&mut h, to, false);
    settle(&mut h);
    let after = view(&h);
    assert_eq!(after.zoom, 1.0);
    assert!(after.center.distance(egui::pos2(3000.0, 2000.0)) < 8.0);
    assert_eq!(h.state().tools.current, Tool::Brush);
    assert_eq!(pixel(&h, 3000, 2000), [255; 4], "the brush did not paint");
}

#[test]
fn without_h_the_hand_still_moves_the_picture() {
    let mut h = with_document(4000, 3000);
    run(&mut h, Command::ZoomActual);
    choose(&mut h, Tool::Hand);
    let before = view(&h);
    common::drag(&mut h, (2000.0, 1500.0), (1900.0, 1500.0));
    let after = view(&h);
    assert_eq!(after.zoom, before.zoom);
    assert!((after.center.x - before.center.x - 100.0).abs() < 2.0);
}

/// Whether the ring of the brush is drawn round `at`.
fn has_ring(h: &App, at: Pos2) -> bool {
    h.output().shapes.iter().any(|s| {
        matches!(&s.shape, Shape::Path(p) if p.closed && p.points.len() == 64
            && p.visual_bounding_rect().center().distance(at) < 1.0)
    })
}

/// Whether something small and straight is: the arm of a crosshair.
fn has_cross(h: &App, at: Pos2) -> bool {
    h.output().shapes.iter().any(|s| {
        matches!(&s.shape, Shape::LineSegment { points: [a, b], .. }
            if *a == at - egui::vec2(9.0, 0.0) && *b == at - egui::vec2(2.0, 0.0))
    })
}

#[test]
fn caps_lock_turns_the_brush_into_a_crosshair_and_back() {
    let mut h = with_document(600, 400);
    choose(&mut h, Tool::Brush);
    let at = screen(&h, 300.0, 200.0);
    point(&mut h, at);
    assert!(has_ring(&h, at) && !has_cross(&h, at));
    key(&mut h, Key::CapsLock, true);
    key(&mut h, Key::CapsLock, false);
    assert!(!has_ring(&h, at) && has_cross(&h, at));
    // With the crosshair chosen in Preferences it is the other way round.
    h.state_mut().settings.view.paint_cursor = PaintCursor::Precise;
    h.step();
    assert!(has_ring(&h, at) && !has_cross(&h, at));
    key(&mut h, Key::CapsLock, true);
    key(&mut h, Key::CapsLock, false);
    assert!(!has_ring(&h, at) && has_cross(&h, at));

    // Pressed while another program was in front: the next letter tells.
    h.state_mut().settings.view.paint_cursor = PaintCursor::BrushTip;
    h.input_mut().events.push(Event::Text("B".into()));
    h.step();
    assert!(h.state().tools.caps && has_cross(&h, at));
    h.input_mut().events.push(Event::Text("b".into()));
    h.step();
    assert!(!h.state().tools.caps && has_ring(&h, at));
}
