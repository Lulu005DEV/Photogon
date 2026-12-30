//! Free transform, Type, Shape and image commands through the UI.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, drag, pixel, settle, with_document};
use egui::{Event, Key, Modifiers};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::tools::Tool;
use photogon_core::{IRect, LayerKind};

fn run(h: &mut App, command: Command) {
    let ctx = h.ctx.clone();
    h.state_mut().run(&ctx, command);
    settle(h);
}

fn active_bounds(h: &App) -> IRect {
    let doc = &h.state().tab().unwrap().doc;
    doc.active_layer().unwrap().pixel_bounds()
}

fn layers(h: &App) -> usize {
    h.state().tab().unwrap().doc.rows().len()
}

#[test]
fn shape_tool_makes_a_vector_layer() {
    let mut h = with_document(200, 200);
    h.state_mut().foreground = [10, 200, 30, 255];
    choose(&mut h, Tool::Rectangle);
    drag(&mut h, (20.0, 30.0), (100.0, 90.0));
    assert_eq!(layers(&h), 2);
    assert_eq!(pixel(&h, 60, 60), [10, 200, 30, 255]);
    let doc = &h.state().tab().unwrap().doc;
    let kind = &doc.active_layer().unwrap().props.kind;
    assert!(matches!(kind, LayerKind::Shape(_)));
    run(&mut h, Command::Rasterize);
    let doc = &h.state().tab().unwrap().doc;
    assert!(matches!(
        doc.active_layer().unwrap().props.kind,
        LayerKind::Raster
    ));
}

#[test]
fn free_transform_moves_and_applies_with_enter() {
    let mut h = with_document(200, 200);
    choose(&mut h, Tool::Rectangle);
    drag(&mut h, (20.0, 20.0), (60.0, 60.0));
    h.key_press_modifiers(Modifiers::COMMAND, Key::T);
    settle(&mut h);
    assert!(h.state().transform.is_some());
    assert!(
        !Command::Save.enabled(h.state()),
        "locked while transforming"
    );
    // Not on the middle: the reference point sits there and moves on its own.
    drag(&mut h, (30.0, 30.0), (90.0, 30.0));
    h.key_press(Key::Enter);
    settle(&mut h);
    assert!(h.state().transform.is_none());
    assert_eq!(active_bounds(&h).x, 80);
    run(&mut h, Command::Undo);
    assert_eq!(active_bounds(&h).x, 20);
}

#[test]
fn escape_cancels_a_transform() {
    let mut h = with_document(100, 100);
    run(&mut h, Command::FreeTransform);
    drag(&mut h, (50.0, 50.0), (70.0, 70.0));
    h.key_press(Key::Escape);
    settle(&mut h);
    assert_eq!(active_bounds(&h), IRect::new(0, 0, 100, 100));
    assert_eq!(h.state().tab().unwrap().history.applied(), 0);
}

#[test]
fn typing_creates_a_text_layer_in_one_step() {
    let mut h = with_document(300, 200);
    choose(&mut h, Tool::Text);
    drag(&mut h, (30.0, 120.0), (30.0, 120.0));
    // The editor takes focus once the click has been released.
    h.run_steps(4);
    h.input_mut().events.push(Event::Text("Hi".into()));
    settle(&mut h);
    h.get_by_label("Done (Ctrl+Enter)").click();
    settle(&mut h);
    assert_eq!(layers(&h), 2);
    assert!(active_bounds(&h).w > 10, "the text was rendered");
    assert_eq!(h.state().tab().unwrap().history.applied(), 1);

    // Clicking elsewhere and leaving the box empty adds nothing.
    drag(&mut h, (200.0, 40.0), (200.0, 40.0));
    h.get_by_label("Cancel (Esc)").click();
    settle(&mut h);
    assert_eq!(layers(&h), 2);
}

#[test]
fn image_commands_change_the_canvas() {
    let mut h = with_document(120, 80);
    run(&mut h, Command::ImageClockwise);
    let doc = &h.state().tab().unwrap().doc;
    assert_eq!((doc.width, doc.height), (80, 120));
    run(&mut h, Command::CanvasSize);
    h.get_by_label("OK").click();
    settle(&mut h);
    run(&mut h, Command::ImageSize);
    h.get_by_label("Cancel").click();
    settle(&mut h);
    assert!(h.state().dialog.is_none());
}
