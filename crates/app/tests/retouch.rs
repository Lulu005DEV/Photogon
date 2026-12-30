//! Clone Stamp, Healing Brush and Pen through the UI.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, button, choose, drag, pixel, screen, settle, with_document};
use egui::{Event, Key, Modifiers};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::tools::Tool;
use photogon_core::LayerKind;

const BLACK: [u8; 4] = [0, 0, 0, 255];
const WHITE: [u8; 4] = [255; 4];

fn run(h: &mut App, command: Command) {
    let ctx = h.ctx.clone();
    h.state_mut().run(&ctx, command);
    settle(h);
}

fn click(h: &mut App, at: (f32, f32), modifiers: Modifiers) {
    let p = screen(h, at.0, at.1);
    h.event(Event::ModifiersChanged(modifiers));
    h.input_mut().events.push(Event::PointerMoved(p));
    h.step();
    button(h, p, true);
    h.step();
    button(h, p, false);
    settle(h);
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    h.step();
}

/// A white canvas with a black square near the top left.
fn spot() -> App {
    let mut h = with_document(200, 200);
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (20.0, 20.0), (60.0, 60.0));
    run(&mut h, Command::FillForeground);
    run(&mut h, Command::Deselect);
    h
}

#[test]
fn clone_stamp_copies_from_the_alt_clicked_point() {
    let mut h = spot();
    choose(&mut h, Tool::Stamp);
    h.state_mut().tools.options.stamp.hardness = 1.0;
    click(&mut h, (40.0, 40.0), Modifiers::ALT);
    assert!(h.state().tools.sources.current().is_some());
    click(&mut h, (140.0, 140.0), Modifiers::NONE);
    assert_eq!(pixel(&h, 140, 140), BLACK);
    run(&mut h, Command::Undo);
    assert_eq!(pixel(&h, 140, 140), WHITE);
}

#[test]
fn healing_brush_removes_a_spot() {
    let mut h = spot();
    choose(&mut h, Tool::Heal);
    h.state_mut().tools.options.heal.size = 80.0;
    h.state_mut().tools.options.heal.hardness = 1.0;
    // Copy from clean paper onto the square.
    click(&mut h, (140.0, 140.0), Modifiers::ALT);
    click(&mut h, (40.0, 40.0), Modifiers::NONE);
    let healed = pixel(&h, 40, 40);
    assert!(healed[0] > 240, "{healed:?}");
}

#[test]
fn pen_draws_a_path_that_fills_and_becomes_a_shape() {
    let mut h = with_document(200, 200);
    common::only_panel(&mut h, photogon::workspace::layout::PanelId::Paths);
    choose(&mut h, Tool::Pen);
    for at in [(20.0, 20.0), (180.0, 20.0), (20.0, 180.0), (20.0, 20.0)] {
        click(&mut h, at, Modifiers::NONE);
        // Keep clicks apart so that they are not read as a double click.
        h.run_steps(30);
    }
    let path = h.state().tab().unwrap().doc.paths[0].clone();
    assert!(path.subpaths[0].closed);
    assert_eq!(path.subpaths[0].anchors.len(), 3);

    h.get_by_label("Fill path with foreground color").click();
    settle(&mut h);
    assert_eq!(pixel(&h, 50, 50), BLACK);
    run(&mut h, Command::Undo);
    h.get_by_label("Load path as a selection").click();
    settle(&mut h);
    assert!(h.state().tab().unwrap().doc.selection.is_some());
    h.get_by_role_and_label(egui::Role::Button, "Shape").click();
    settle(&mut h);
    let doc = &h.state().tab().unwrap().doc;
    let kind = &doc.active_layer().unwrap().props.kind;
    assert!(matches!(kind, LayerKind::Shape(_)));
}

#[test]
fn pen_dragging_makes_curves_and_backspace_removes_points() {
    let mut h = with_document(200, 200);
    choose(&mut h, Tool::Pen);
    drag(&mut h, (40.0, 100.0), (80.0, 60.0));
    h.run_steps(30);
    click(&mut h, (160.0, 100.0), Modifiers::NONE);
    let anchors = |h: &App| {
        h.state().tab().unwrap().doc.paths[0].subpaths[0]
            .anchors
            .clone()
    };
    let first = anchors(&h)[0];
    assert_ne!(first.after, first.point, "dragged out a handle");
    assert_eq!(anchors(&h).len(), 2);
    h.key_press(Key::Backspace);
    settle(&mut h);
    assert_eq!(anchors(&h).len(), 1);
}
