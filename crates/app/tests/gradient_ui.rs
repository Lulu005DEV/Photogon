//! Classic Gradient: a gradient that waits on the canvas, its stops, the
//! Gradients panel and the options bar.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, drag, pixel, run_command, settle, with_document};
use egui::Key;
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::tools::Tool;

fn steps(h: &App) -> usize {
    h.state().tab().unwrap().history.applied()
}

fn black_to_white(h: &mut App) {
    h.state_mut().foreground = [0, 0, 0, 255];
    h.state_mut().background = [255, 255, 255, 255];
    // These are about Classic Gradient, which paints into the layer.
    h.state_mut().tools.options.gradient_classic = true;
    choose(h, Tool::Gradient);
}

fn key(h: &mut App, key: Key) {
    h.key_press(key);
    settle(h);
}

#[test]
fn a_drag_leaves_the_gradient_waiting_and_enter_applies_it_as_one_step() {
    let mut h = with_document(200, 100);
    black_to_white(&mut h);
    drag(&mut h, (20.0, 50.0), (180.0, 50.0));
    assert!(h.state().gradient.is_some(), "still editable");
    assert_eq!(steps(&h), 0, "nothing committed yet");
    let shown = (pixel(&h, 30, 50)[0], pixel(&h, 170, 50)[0]);
    assert!(
        shown.0 < 60 && shown.1 > 200,
        "the preview is on screen: {shown:?}"
    );

    key(&mut h, Key::Enter);
    assert!(h.state().gradient.is_none() && h.state().preview.is_none());
    assert_eq!(steps(&h), 1);
    assert_eq!((pixel(&h, 30, 50)[0], pixel(&h, 170, 50)[0]), shown);
    run_command(&mut h, Command::Undo);
    assert_eq!(pixel(&h, 30, 50), [255, 255, 255, 255]);
}

#[test]
fn escape_drops_a_waiting_gradient() {
    let mut h = with_document(200, 100);
    black_to_white(&mut h);
    drag(&mut h, (20.0, 50.0), (180.0, 50.0));
    key(&mut h, Key::Escape);
    assert!(h.state().gradient.is_none());
    assert_eq!(steps(&h), 0);
    assert_eq!(pixel(&h, 30, 50), [255, 255, 255, 255]);
}

#[test]
fn dragging_an_end_handle_reshapes_the_gradient() {
    let mut h = with_document(200, 100);
    black_to_white(&mut h);
    drag(&mut h, (20.0, 50.0), (180.0, 50.0));
    assert!(
        pixel(&h, 100, 50)[0] > 90 && pixel(&h, 100, 50)[0] < 160,
        "mid gray in the middle"
    );
    drag(&mut h, (180.0, 50.0), (60.0, 50.0));
    assert!(h.state().gradient.is_some());
    assert!(pixel(&h, 100, 50)[0] > 245, "the gradient now ends at 60");
    assert_eq!(steps(&h), 0);
}

#[test]
fn stops_are_added_on_the_line_and_moved_on_the_canvas() {
    let mut h = with_document(200, 100);
    black_to_white(&mut h);
    drag(&mut h, (20.0, 50.0), (180.0, 50.0));
    drag(&mut h, (100.0, 50.0), (100.0, 50.0));
    let ramp = h.state().tools.options.gradient_ramp.clone().unwrap();
    assert_eq!(ramp.stops.len(), 3, "a click on the line adds a stop");
    assert_eq!(h.state().gradients.selected, 1);
    drag(&mut h, (100.0, 50.0), (60.0, 50.0));
    let ramp = h.state().tools.options.gradient_ramp.clone().unwrap();
    assert!((ramp.stops[1].pos - 0.25).abs() < 0.03, "{:?}", ramp.stops);
    key(&mut h, Key::Delete);
    assert_eq!(
        h.state()
            .tools
            .options
            .gradient_ramp
            .as_ref()
            .unwrap()
            .stops
            .len(),
        2
    );
    assert!(
        h.state().tab().unwrap().doc.layer_count() > 0,
        "Delete must not delete the layer"
    );
}

#[test]
fn choosing_another_tool_applies_the_gradient() {
    let mut h = with_document(200, 100);
    black_to_white(&mut h);
    drag(&mut h, (20.0, 50.0), (180.0, 50.0));
    choose(&mut h, Tool::Brush);
    settle(&mut h);
    assert!(h.state().gradient.is_none());
    assert_eq!(steps(&h), 1);
    assert!(pixel(&h, 30, 50)[0] < 60);
}

#[test]
fn undo_drops_a_waiting_gradient_and_other_commands_apply_it_first() {
    let mut h = with_document(200, 100);
    black_to_white(&mut h);
    drag(&mut h, (20.0, 50.0), (180.0, 50.0));
    run_command(&mut h, Command::Undo);
    assert!(h.state().gradient.is_none());
    assert_eq!(steps(&h), 0);
    assert_eq!(pixel(&h, 30, 50), [255, 255, 255, 255]);

    drag(&mut h, (20.0, 50.0), (180.0, 50.0));
    run_command(&mut h, Command::Invert);
    assert!(h.state().gradient.is_none());
    assert_eq!(steps(&h), 2, "the gradient, then the invert");
    assert!(pixel(&h, 30, 50)[0] > 200, "inverted after being applied");
}

#[test]
fn options_change_the_waiting_gradient_at_once() {
    let mut h = with_document(200, 100);
    black_to_white(&mut h);
    drag(&mut h, (20.0, 50.0), (180.0, 50.0));
    h.get_by_label("Reverse").click();
    settle(&mut h);
    assert!(
        pixel(&h, 30, 50)[0] > 200 && pixel(&h, 170, 50)[0] < 60,
        "reversed"
    );
    h.state_mut().tools.options.gradient_opacity = 0.5;
    h.step();
    settle(&mut h);
    assert!(
        pixel(&h, 170, 50)[0] > 100,
        "half strength leaves the paper showing"
    );
}

#[test]
fn the_gradient_does_nothing_on_a_locked_layer() {
    let mut h = with_document(200, 100);
    black_to_white(&mut h);
    let id = h.state().tab().unwrap().doc.active.unwrap();
    h.state_mut()
        .tab_mut()
        .unwrap()
        .doc
        .layer_mut(id)
        .unwrap()
        .props
        .locks
        .pixels = true;
    drag(&mut h, (20.0, 50.0), (180.0, 50.0));
    assert!(h.state().gradient.is_none());
    assert_eq!(pixel(&h, 30, 50), [255, 255, 255, 255]);
}
