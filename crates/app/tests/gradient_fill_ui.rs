//! The Gradient tool's usual way of working: editable Gradient Fill layers.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, click, drag, frames, pixel, run_command, settle, steps, with_document};
use egui::Key;
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::tools::Tool;
use photogon_core::fill::{Fill, GradientFill};
use photogon_core::paint::gradient::GradientShape;
use photogon_core::{IRect, LayerKind};

fn start() -> App {
    let mut h = with_document(640, 420);
    h.state_mut().foreground = [0, 0, 0, 255];
    h.state_mut().background = [255, 255, 255, 255];
    choose(&mut h, Tool::Gradient);
    h
}

fn layers(h: &App) -> usize {
    h.state().tab().unwrap().doc.layer_count()
}

fn fill(h: &App) -> GradientFill {
    let doc = &h.state().tab().unwrap().doc;
    let LayerKind::Fill(f) = &doc.active_layer().unwrap().props.kind else {
        unreachable!("the active layer is not a fill")
    };
    let Fill::Gradient(g) = f.as_ref() else {
        unreachable!("not a gradient")
    };
    g.clone()
}

fn line(h: &App) -> [i32; 4] {
    let (a, b) = fill(h).line(IRect::new(0, 0, 640, 420));
    [a.0, a.1, b.0, b.1].map(|v| v.round() as i32)
}

#[test]
fn a_drag_makes_a_fill_layer_in_one_step_and_leaves_the_picture_alone() {
    let mut h = start();
    drag(&mut h, (120.0, 210.0), (520.0, 210.0));
    assert_eq!((layers(&h), steps(&h)), (2, 1));
    assert_eq!(line(&h), [120, 210, 520, 210]);
    assert!(pixel(&h, 140, 210)[0] < 20 && pixel(&h, 500, 210)[0] > 235);
    // New gradients mix the way the eye judges, so halfway is darker than
    // the mean of the two values.
    assert!(pixel(&h, 320, 50)[0].abs_diff(99) < 4);
    let doc = &h.state().tab().unwrap().doc;
    let below = doc.layer(doc.root()[0]).unwrap();
    assert_eq!(below.pixels.get8(140, 210), [255; 4]);
    run_command(&mut h, Command::Undo);
    assert_eq!(layers(&h), 1);
}

#[test]
fn the_ends_and_stops_are_dragged_on_the_canvas_afterwards() {
    let mut h = start();
    drag(&mut h, (120.0, 210.0), (520.0, 210.0));
    drag(&mut h, (520.0, 210.0), (320.0, 330.0));
    assert_eq!((layers(&h), steps(&h)), (2, 2));
    assert_eq!(line(&h), [120, 210, 320, 330]);
    // A click on the line adds a stop, which a drag moves.
    drag(&mut h, (220.0, 270.0), (220.0, 270.0));
    assert_eq!(fill(&h).ramp.stops.len(), 3);
    drag(&mut h, (220.0, 270.0), (170.0, 240.0));
    let pos = fill(&h).ramp.stops[1].pos;
    assert!((pos - 0.25).abs() < 0.03, "{pos}");
    h.key_press(Key::Delete);
    settle(&mut h);
    assert_eq!(fill(&h).ramp.stops.len(), 2, "Delete took the stop");
    assert_eq!(layers(&h), 2, "and not the layer");
    // A drag away from the line lays the same gradient anew.
    drag(&mut h, (600.0, 40.0), (600.0, 400.0));
    assert_eq!((layers(&h), line(&h)), (2, [600, 40, 600, 400]));
}

#[test]
fn the_options_bar_and_the_layer_stay_in_step() {
    let mut h = start();
    drag(&mut h, (120.0, 210.0), (520.0, 210.0));
    click(&mut h, "Radial Gradient");
    settle(&mut h);
    assert_eq!(fill(&h).shape, GradientShape::Radial);
    assert_eq!(line(&h), [120, 210, 520, 210], "along the same line");
    // The Properties panel has a box of the same name; this is the bar's.
    let boxes: Vec<_> = h
        .query_all_by_label("Reverse")
        .map(|n| n.rect().center())
        .collect();
    let bar = boxes.into_iter().find(|p| p.y < 60.0).unwrap();
    common::mouse::click_at(&mut h, bar, egui::PointerButton::Primary);
    settle(&mut h);
    assert!(pixel(&h, 121, 210)[0] > 240);
    let before = steps(&h);
    run_command(&mut h, Command::Undo);
    assert_eq!(steps(&h), before - 1);
    assert!(pixel(&h, 121, 210)[0] < 15);
    frames(&mut h);
    assert!(
        !h.state().tools.options.gradient_reverse,
        "undone in the bar too"
    );
    // The foreground color no longer matters to this layer.
    h.state_mut().foreground = [255, 0, 0, 255];
    frames(&mut h);
    assert!(pixel(&h, 121, 210)[0] < 15);
    // Another layer gets the tool's own gradient, which follows the colors.
    let below = h.state().tab().unwrap().doc.root()[0];
    h.state_mut().tab_mut().unwrap().doc.active = Some(below);
    frames(&mut h);
    assert!(h.state().tools.options.gradient_ramp.is_none());
    drag(&mut h, (120.0, 300.0), (520.0, 300.0));
    assert_eq!(layers(&h), 3);
    assert_eq!(fill(&h).ramp.stops[0].color, [255, 0, 0, 255]);
}

#[test]
fn a_selection_becomes_the_mask() {
    let mut h = start();
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (100.0, 100.0), (300.0, 300.0));
    choose(&mut h, Tool::Gradient);
    drag(&mut h, (120.0, 200.0), (280.0, 200.0));
    let doc = &h.state().tab().unwrap().doc;
    assert!(doc.active_layer().unwrap().mask.is_some() && doc.selection.is_none());
    assert!(pixel(&h, 130, 200)[0] < 40);
    assert_eq!(pixel(&h, 60, 200), [255; 4]);
}

#[test]
fn classic_paints_into_the_layer_and_a_short_drag_makes_nothing() {
    let mut h = start();
    drag(&mut h, (120.0, 200.0), (120.0, 200.0));
    assert_eq!((layers(&h), steps(&h)), (1, 0));
    h.state_mut().tools.options.gradient_classic = true;
    drag(&mut h, (120.0, 210.0), (520.0, 210.0));
    h.key_press(Key::Enter);
    settle(&mut h);
    assert_eq!((layers(&h), steps(&h)), (1, 1));
    let doc = &h.state().tab().unwrap().doc;
    assert!(doc.active_layer().unwrap().pixels.get8(140, 210)[0] < 20);
}

#[test]
fn the_bar_has_a_button_for_each_type() {
    let mut h = start();
    for name in ["Linear", "Radial", "Angle", "Reflected", "Diamond"] {
        h.get_by_label(&format!("{name} Gradient"));
    }
    click(&mut h, "Diamond Gradient");
    assert_eq!(
        h.state().tools.options.gradient_shape,
        GradientShape::Diamond
    );
}

#[test]
fn a_double_click_on_a_stop_asks_for_its_color() {
    let mut h = start();
    drag(&mut h, (120.0, 210.0), (520.0, 210.0));
    let at = common::screen(&h, 120.0, 210.0);
    common::mouse::double_click(&mut h, at);
    assert!(photogon::color_picker::is_open(&h.ctx));
}
