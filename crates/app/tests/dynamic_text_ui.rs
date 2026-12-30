//! 0.3 Phase 16: Dynamic Text on the canvas, and placeholder text.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, click_apart, drag, run_command, settle, text_layer, with_document};
use egui::Key;
use egui_kittest::kittest::Queryable;
use photogon::commands::Command as C;
use photogon::tools::Tool;
use photogon_core::LayerKind;
use photogon_core::doc::{DynamicShape, TextSpec};

fn spec(h: &App) -> TextSpec {
    let doc = &h.state().tab().unwrap().doc;
    match &doc.active_layer().unwrap().props.kind {
        LayerKind::Text(s) => (**s).clone(),
        other => panic!("not text: {other:?}"),
    }
}

/// "ROUND AND ROUND" on a circle, in the middle of a 600 x 400 page.
fn circle() -> App {
    let mut h = with_document(600, 400);
    // The buttons are in Properties and on the task bar as well.
    h.state_mut().settings.look.task_bar = false;
    common::only_panel(&mut h, photogon::workspace::layout::PanelId::Layers);
    text_layer(&mut h, (200.0, 200.0), "ROUND AND ROUND");
    h.get_by_label("Dynamic Text: Circle").click();
    settle(&mut h);
    h
}

#[test]
fn a_button_puts_text_on_a_circle_and_straightens_it() {
    let mut h = circle();
    let s = spec(&h);
    assert_eq!(s.dynamic().unwrap().shape, DynamicShape::Circle);
    assert!((30.0..60.0).contains(&s.size), "{}", s.size);
    let b = h
        .state()
        .tab()
        .unwrap()
        .doc
        .active_layer()
        .unwrap()
        .pixel_bounds();
    assert!(b.h > 100 && (b.w - b.h).abs() < 20, "round: {b:?}");
    h.get_by_label_contains("Click to make it straight").click();
    settle(&mut h);
    let s = spec(&h);
    assert!(s.on_path.is_none());
    let b = h
        .state()
        .tab()
        .unwrap()
        .doc
        .active_layer()
        .unwrap()
        .pixel_bounds();
    assert!(b.w > 4 * b.h, "one line again: {b:?}");
    run_command(&mut h, C::Undo);
    assert!(spec(&h).dynamic().is_some());
}

#[test]
fn path_selection_drags_the_ends_and_the_text_follows() {
    let mut h = circle();
    choose(&mut h, Tool::PathSelect);
    let handles = photogon::tools::text_line_handles(h.state());
    assert_eq!(handles.len(), 3);
    let before = spec(&h).size;
    // From the bottom, where the ends meet, a quarter of the way round.
    let (start, right) = (handles[0].1, handles[1].1);
    let b = h
        .state()
        .tab()
        .unwrap()
        .doc
        .active_layer()
        .unwrap()
        .pixel_bounds();
    let middle = (b.x as f32 + b.w as f32 / 2.0, b.y as f32 + b.h as f32 / 2.0);
    let r = right.distance(egui::pos2(middle.0, middle.1));
    drag(&mut h, (start.x, start.y), (middle.0 - r, middle.1));
    let after = spec(&h);
    let [a, b] = after.dynamic().unwrap().span;
    let part = b - a;
    assert!((part - 0.75).abs() < 0.05, "{a} to {b}");
    assert!(after.size < before * 0.85, "{} from {before}", after.size);
    // Direct Selection bends the line itself.
    choose(&mut h, Tool::DirectSelect);
    let old = after.on_path.unwrap().commands;
    drag(&mut h, (start.x, start.y), (start.x, start.y + 40.0));
    assert_ne!(spec(&h).on_path.unwrap().commands, old);
}

#[test]
fn new_text_holds_a_placeholder_to_type_over() {
    let mut h = with_document(400, 300);
    h.state_mut().settings.placeholder.point = "Your words".into();
    choose(&mut h, Tool::Text);
    click_apart(&mut h, (50.0, 100.0));
    assert_eq!(spec(&h).text, "Your words");
    h.input_mut().events.push(egui::Event::Text("Hi".into()));
    settle(&mut h);
    assert_eq!(spec(&h).text, "Hi", "typing takes its place");
    h.key_press(Key::Escape);
    settle(&mut h);
    // A box gets the longer one.
    drag(&mut h, (50.0, 50.0), (350.0, 250.0));
    assert!(spec(&h).text.starts_with("Lorem ipsum dolor"));
    h.key_press(Key::Escape);
    settle(&mut h);
    h.state_mut().settings.placeholder.fill = false;
    click_apart(&mut h, (50.0, 100.0));
    assert_eq!(spec(&h).text, "");
}

#[test]
fn a_box_resizes_its_text() {
    let mut h = with_document(600, 400);
    common::only_panel(&mut h, photogon::workspace::layout::PanelId::Properties);
    choose(&mut h, Tool::Text);
    drag(&mut h, (50.0, 50.0), (550.0, 350.0));
    h.input_mut().events.push(egui::Event::Text("Big".into()));
    settle(&mut h);
    let before = spec(&h).size;
    h.get_by_label("Resize text to fit its box").click();
    settle(&mut h);
    assert!(spec(&h).size > before * 2.0, "{}", spec(&h).size);
}
