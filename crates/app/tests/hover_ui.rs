//! Groups of tools that open when the pointer rests on them, and Quick
//! Compare at the foot of the strip.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, frames, with_document};
use egui::{Event, Key, Pos2, vec2};
use egui_kittest::kittest::Queryable;
use photogon::canvas::compare::Layout;
use photogon::tools::Tool;

const FACE: &str = "Rectangular Marquee Tool (M)";
const ROW: &str = "Elliptical Marquee M";
const LASSO: &str = "Lasso Tool (L)";
const LASSO_ROW: &str = "Polygonal Lasso L";

fn point(h: &mut App, at: Pos2) {
    h.input_mut().events.push(Event::PointerMoved(at));
    h.step();
}

fn wait(h: &mut App, frames: usize) {
    for _ in 0..frames {
        h.step();
    }
}

fn centre(h: &App, label: &str) -> Pos2 {
    h.get_by_label(label).rect().center()
}

fn open(h: &App, row: &str) -> bool {
    h.query_by_label(row).is_some()
}

fn start() -> App {
    let mut h = with_document(100, 100);
    frames(&mut h);
    h
}

#[test]
fn a_group_opens_under_a_resting_pointer_and_closes_when_it_leaves() {
    let mut h = start();
    let face = centre(&h, FACE);
    point(&mut h, face);
    wait(&mut h, 6);
    assert!(!open(&h, ROW), "passing by opens nothing");
    wait(&mut h, 20);
    assert!(open(&h, ROW));
    // On the flyout it stays open for as long as you like.
    let row = centre(&h, ROW);
    point(&mut h, row);
    wait(&mut h, 60);
    assert!(open(&h, ROW));
    point(&mut h, face + vec2(500.0, 200.0));
    wait(&mut h, 40);
    assert!(!open(&h, ROW));
}

#[test]
fn a_row_is_chosen_with_one_click() {
    let mut h = start();
    let face = centre(&h, FACE);
    point(&mut h, face);
    wait(&mut h, 26);
    h.get_by_label(ROW).click();
    frames(&mut h);
    assert_eq!(h.state().tools.current, Tool::EllipseSelect);
    assert!(!open(&h, ROW));
}

#[test]
fn the_next_group_opens_at_once_while_one_is_open() {
    let mut h = start();
    let (face, lasso) = (centre(&h, FACE), centre(&h, LASSO));
    point(&mut h, face);
    wait(&mut h, 26);
    point(&mut h, lasso);
    wait(&mut h, 8);
    assert!(open(&h, LASSO_ROW));
    assert!(!open(&h, ROW), "one flyout at a time");
}

#[test]
fn a_click_on_the_button_closes_the_flyout_and_it_stays_closed() {
    let mut h = start();
    let face = centre(&h, FACE);
    point(&mut h, face);
    wait(&mut h, 26);
    common::button(&mut h, face, true);
    common::button(&mut h, face, false);
    wait(&mut h, 60);
    assert_eq!(h.state().tools.current, Tool::RectSelect);
    assert!(!open(&h, ROW));
}

#[test]
fn it_can_be_turned_off_which_brings_the_corner_mark_back() {
    let mut h = start();
    assert!(h.query_by_label("More M tools").is_none());
    h.state_mut().settings.look.hover_groups = false;
    frames(&mut h);
    assert!(h.query_by_label("More M tools").is_some());
    let face = centre(&h, FACE);
    point(&mut h, face);
    wait(&mut h, 60);
    assert!(!open(&h, ROW));
}

#[test]
fn quick_compare_has_a_button_three_views_and_done() {
    let mut h = start();
    h.get_by_label("Quick Compare: before and after").click();
    frames(&mut h);
    let layout = |h: &App| h.state().workspace.compare.as_ref().map(|c| c.layout);
    assert_eq!(layout(&h), Some(Layout::LeftRight));
    h.get_by_label("Top/Bottom").click();
    frames(&mut h);
    assert_eq!(layout(&h), Some(Layout::TopBottom));
    let bar = h.get_by_label("Quick Compare divider").rect();
    assert!(bar.width() > bar.height() * 5.0, "it lies across: {bar:?}");
    h.get_by_label("Single View").click();
    frames(&mut h);
    assert!(h.query_by_label("Quick Compare divider").is_none());
    h.get_by_label("After").click();
    frames(&mut h);
    assert!(!h.state().workspace.compare.as_ref().unwrap().before);
    h.get_by_label("Done").click();
    frames(&mut h);
    assert_eq!(layout(&h), None);
}

#[test]
fn escape_leaves_quick_compare() {
    let mut h = start();
    h.get_by_label("Quick Compare: before and after").click();
    frames(&mut h);
    h.key_press(Key::Escape);
    frames(&mut h);
    assert!(h.state().workspace.compare.is_none());
}

#[test]
fn the_picture_can_be_moved_while_comparing() {
    let mut h = start();
    common::choose(&mut h, Tool::Brush);
    // A picture that fits its window has nowhere to go.
    h.state_mut().tab_mut().unwrap().view.zoom = 24.0;
    h.get_by_label("Quick Compare: before and after").click();
    frames(&mut h);
    let before = h.state().tab().unwrap().view.center;
    let at = h.state().workspace.geometry.canvas.center() + vec2(60.0, 0.0);
    common::drag_screen(&mut h, at, at + vec2(0.0, 90.0));
    frames(&mut h);
    let after = h.state().tab().unwrap().view.center;
    assert!((after - before).length() > 3.0, "{before:?} {after:?}");
    assert!(!h.state().tab().unwrap().modified(), "nothing was painted");
}
