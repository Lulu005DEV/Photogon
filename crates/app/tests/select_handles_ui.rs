//! 0.4.1: a selection has handles all the time. They scale it, the place
//! beside it turns it, and OK or Cancel by the box ends that.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, RED, choose, drag, frames, pixel, run_command, screen, settle, with_document};
use egui::{Modifiers, vec2};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command as C;
use photogon::tools::Tool;
use photogon_core::{IRect, select};

/// A red block from (200, 100) to (400, 250) on white, and it is selected.
fn selected(tool: Tool) -> App {
    let mut h = with_document(640, 420);
    h.state_mut().foreground = RED;
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (200.0, 100.0), (400.0, 250.0));
    run_command(&mut h, C::FillForeground);
    choose(&mut h, tool);
    settle(&mut h);
    h
}

fn outline(h: &App) -> Option<IRect> {
    select::bounds(&h.state().tab().unwrap().doc)
}

fn near(a: IRect, b: IRect) -> bool {
    let far = |p: i32, q: i32| (p - q).abs() <= 2;
    far(a.x, b.x) && far(a.y, b.y) && far(a.w, b.w) && far(a.h, b.h)
}

fn say(h: &mut App, label: &str) {
    frames(h);
    h.get_by_label(label).click();
    settle(h);
}

#[test]
fn with_a_selection_tool_the_handles_scale_the_outline() {
    let mut h = selected(Tool::RectSelect);
    drag(&mut h, (400.0, 250.0), (500.0, 325.0));
    let s = h.state().transform.as_ref().unwrap();
    assert!(s.outline, "the picture stays");
    say(&mut h, "OK");
    assert!(h.state().transform.is_none());
    let b = outline(&h).unwrap();
    assert!(near(b, IRect::new(200, 100, 300, 225)), "{b:?}");
    assert_eq!(pixel(&h, 450, 280), [255; 4]);
    // The handles are there again, and Cancel changes nothing.
    drag(&mut h, (500.0, 325.0), (300.0, 175.0));
    say(&mut h, "Cancel");
    assert_eq!(outline(&h), Some(b));
}

#[test]
fn with_the_move_tool_they_scale_the_picture_in_it() {
    let mut h = selected(Tool::Move);
    drag(&mut h, (400.0, 250.0), (500.0, 325.0));
    assert!(!h.state().transform.as_ref().unwrap().outline);
    say(&mut h, "OK");
    assert_eq!(pixel(&h, 450, 280), RED);
    let b = outline(&h).unwrap();
    assert!(
        near(b, IRect::new(200, 100, 300, 225)),
        "both go together: {b:?}"
    );
}

#[test]
fn just_outside_a_drag_turns_the_selection() {
    let mut h = selected(Tool::EllipseSelect);
    let scale = h.state().tab().unwrap().view.scale();
    let gap = 14.0 / scale;
    drag(&mut h, (400.0 + gap, 175.0), (300.0, 290.0));
    let turned = h.state().transform.as_ref().unwrap().params.angle;
    assert!((turned.to_degrees() - 90.0).abs() < 8.0, "{turned}");
    say(&mut h, "OK");
    let b = outline(&h).unwrap();
    assert!(b.h > b.w, "it stands on its side: {b:?}");
}

#[test]
fn the_picture_can_be_taken_along_and_that_is_remembered() {
    let mut h = selected(Tool::Lasso);
    drag(&mut h, (400.0, 250.0), (500.0, 325.0));
    say(&mut h, "Picture");
    let s = h.state().transform.as_ref().unwrap();
    assert!(!s.outline && (s.params.scale - vec2(1.5, 1.5)).length() < 0.02);
    say(&mut h, "OK");
    assert_eq!(pixel(&h, 450, 280), RED);
    drag(&mut h, (500.0, 325.0), (560.0, 370.0));
    assert!(!h.state().transform.as_ref().unwrap().outline);
    say(&mut h, "Outline only");
    let s = h.state().transform.as_ref().unwrap();
    assert!(s.outline && s.params.scale.x > 1.1);
}

#[test]
fn the_handles_stay_on_the_selection_whatever_the_layer_holds() {
    let mut h = selected(Tool::Move);
    // A layer with a small spot of paint inside the selection.
    run_command(&mut h, C::NewLayer);
    let doc = &mut h.state_mut().tab_mut().unwrap().doc;
    let spot = IRect::new(250, 150, 20, 20);
    let blue = vec![[0, 0, 200, 255]; spot.area()];
    doc.active_layer_mut().unwrap().write_canvas8(spot, &blue);
    settle(&mut h);
    drag(&mut h, (400.0, 250.0), (600.0, 400.0));
    let s = h.state().transform.as_ref().unwrap();
    assert_eq!(
        (s.outline, s.bounds),
        (false, IRect::new(200, 100, 200, 150))
    );
    say(&mut h, "OK");
    assert_eq!(
        pixel(&h, 320, 220),
        [0, 0, 200, 255],
        "twice as far, twice as big"
    );
    // Text is not pixels: only the outline goes.
    common::text_layer(&mut h, (30.0, 350.0), "Hello");
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (100.0, 50.0), (200.0, 150.0));
    choose(&mut h, Tool::Move);
    drag(&mut h, (200.0, 150.0), (250.0, 200.0));
    assert!(h.state().transform.as_ref().unwrap().outline);
    say(&mut h, "OK");
    assert!(near(outline(&h).unwrap(), IRect::new(100, 50, 150, 150)));
}

#[test]
fn a_click_leaves_no_box_behind() {
    let mut h = selected(Tool::RectSelect);
    let before = outline(&h);
    drag(&mut h, (400.0, 250.0), (400.0, 250.0));
    assert!(h.state().transform.is_none());
    assert_eq!(outline(&h), before, "a click on a handle does nothing");
    let gap = 14.0 / h.state().tab().unwrap().view.scale();
    drag(&mut h, (400.0 + gap, 175.0), (400.0 + gap, 175.0));
    assert!(h.state().transform.is_none());
    assert_eq!(outline(&h), None, "a click beside it takes it away");
}

#[test]
fn a_click_beside_the_box_still_works_the_wand() {
    let mut h = selected(Tool::Wand);
    let gap = 14.0 / h.state().tab().unwrap().view.scale();
    drag(&mut h, (400.0 + gap, 175.0), (400.0 + gap, 175.0));
    assert!(h.state().transform.is_none());
    let b = outline(&h).unwrap();
    assert_eq!(b, IRect::new(0, 0, 640, 420), "all of the white");
}

#[test]
fn another_tool_says_ok() {
    let mut h = selected(Tool::Move);
    drag(&mut h, (400.0, 250.0), (500.0, 325.0));
    h.get_by_label("Hand Tool (H)").click();
    settle(&mut h);
    assert!(h.state().transform.is_none());
    assert_eq!(h.state().tools.current, Tool::Hand);
    assert_eq!(pixel(&h, 450, 280), RED);
}

#[test]
fn shift_adds_and_a_selection_brush_paints() {
    let mut h = selected(Tool::RectSelect);
    let (a, b) = (screen(&h, 400.0, 250.0), screen(&h, 450.0, 300.0));
    common::mouse::drag_with(&mut h, a, b, Modifiers::SHIFT);
    settle(&mut h);
    assert!(h.state().transform.is_none());
    assert_eq!(outline(&h), Some(IRect::new(200, 100, 250, 200)), "added");
    choose(&mut h, Tool::SelectionBrush);
    drag(&mut h, (450.0, 300.0), (500.0, 340.0));
    assert!(h.state().transform.is_none());
}
