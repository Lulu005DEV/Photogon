//! The tool flyouts: opened by holding the button down, and drawn with icons.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, button, frames, with_document};
use egui::{Event, Key, Modifiers, Pos2, Rect, Shape, vec2};
use egui_kittest::kittest::Queryable;
use photogon::tools::Tool;

const FACE: &str = "Rectangular Marquee Tool (M)";
const ELLIPSE: &str = "Elliptical Marquee M";

fn current(h: &App) -> Tool {
    h.state().tools.current
}

fn point(h: &mut App, at: Pos2) {
    h.input_mut().events.push(Event::PointerMoved(at));
    h.step();
}

fn steps(h: &mut App, n: usize) {
    for _ in 0..n {
        h.step();
    }
}

fn centre(h: &App, label: &str) -> Pos2 {
    h.get_by_label(label).rect().center()
}

fn open(h: &App) -> bool {
    h.query_by_label(ELLIPSE).is_some()
}

/// A harness on the Move tool, with the layout settled.
fn start() -> App {
    let mut h = with_document(100, 100);
    frames(&mut h);
    h.key_press_modifiers(Modifiers::NONE, Key::V);
    frames(&mut h);
    assert_eq!(current(&h), Tool::Move);
    h
}

#[test]
fn holding_a_group_button_opens_its_flyout_without_a_click() {
    let mut h = start();
    let face = centre(&h, FACE);
    point(&mut h, face);
    button(&mut h, face, true);
    steps(&mut h, 10);
    assert!(!open(&h), "a tenth of a second is only a press");
    steps(&mut h, 30);
    assert!(open(&h), "held for two thirds of a second");
    assert_eq!(current(&h), Tool::Move, "nothing was chosen yet");
}

#[test]
fn the_click_that_ends_a_hold_does_not_choose_the_face_tool() {
    let mut h = start();
    let face = centre(&h, FACE);
    point(&mut h, face);
    button(&mut h, face, true);
    steps(&mut h, 40);
    button(&mut h, face, false);
    frames(&mut h);
    assert!(open(&h), "the flyout stays open for a second click");
    assert_eq!(current(&h), Tool::Move);
    // And a click on a row afterwards works as always.
    h.get_by_label(ELLIPSE).click();
    frames(&mut h);
    assert_eq!(current(&h), Tool::EllipseSelect);
    assert!(!open(&h), "choosing closes it");
}

#[test]
fn letting_go_over_a_row_chooses_it() {
    let mut h = start();
    let face = centre(&h, FACE);
    point(&mut h, face);
    button(&mut h, face, true);
    steps(&mut h, 40);
    let row = centre(&h, ELLIPSE);
    point(&mut h, row);
    point(&mut h, row);
    button(&mut h, row, false);
    frames(&mut h);
    assert_eq!(current(&h), Tool::EllipseSelect);
    assert!(!open(&h));
    assert!(h.query_by_label("Elliptical Marquee Tool (M)").is_some());
}

#[test]
fn a_short_click_still_chooses_the_face_tool_and_opens_nothing() {
    let mut h = start();
    let face = centre(&h, FACE);
    point(&mut h, face);
    button(&mut h, face, true);
    steps(&mut h, 3);
    button(&mut h, face, false);
    frames(&mut h);
    assert_eq!(current(&h), Tool::RectSelect);
    assert!(!open(&h));
}

#[test]
fn a_press_that_wanders_off_opens_nothing() {
    let mut h = start();
    let face = centre(&h, FACE);
    point(&mut h, face);
    button(&mut h, face, true);
    point(&mut h, face + vec2(0.0, 40.0));
    steps(&mut h, 40);
    assert!(!open(&h));
    button(&mut h, face + vec2(0.0, 40.0), false);
    frames(&mut h);
    assert_eq!(current(&h), Tool::Move, "it was dragged away, not clicked");
}

/// Every shape in the output, with groups of shapes taken apart.
fn flatten<'a>(shape: &'a Shape, out: &mut Vec<&'a Shape>) {
    match shape {
        Shape::Vec(inner) => inner.iter().for_each(|s| flatten(s, out)),
        other => out.push(other),
    }
}

/// How many lines, rings or dots are drawn inside `zone`.
fn strokes_in(h: &App, zone: Rect) -> usize {
    let mut all = Vec::new();
    for clipped in &h.output().shapes {
        flatten(&clipped.shape, &mut all);
    }
    all.into_iter()
        .filter(|s| !matches!(s, Shape::Rect(_) | Shape::Text(_) | Shape::Noop))
        .filter(|s| zone.contains_rect(s.visual_bounding_rect()))
        .count()
}

#[test]
fn every_row_of_every_flyout_has_an_icon_drawn_beside_its_name() {
    let mut h = start();
    h.state_mut().settings.look.hover_groups = false;
    frames(&mut h);
    for letter in ["M", "L", "W", "C"] {
        h.get_by_label(&format!("More {letter} tools")).click();
        frames(&mut h);
        let tools: Vec<_> = Tool::ALL
            .iter()
            .filter(|t| t.key().is_some_and(|k| k.name() == letter) && t.available())
            .collect();
        assert!(tools.len() >= 2, "{letter} is a group");
        for tool in tools {
            let label = format!("{} {letter}", tool.label());
            let row = h.get_by_label(&label).rect();
            let zone = Rect::from_min_size(row.min, vec2(36.0, row.height()));
            assert!(strokes_in(&h, zone) >= 1, "no icon drawn for {label}");
        }
        h.key_press(Key::Escape);
        frames(&mut h);
    }
}
