//! Drives the paint tools with real pointer input on the canvas.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, drag, pixel, settle, with_document};
use egui::{Key, Modifiers};
use photogon::tools::Tool;

fn press_key(h: &mut App, key: Key) {
    h.key_press(key);
    settle(h);
}

fn steps(h: &App) -> usize {
    h.state().tab().unwrap().history.applied()
}

#[test]
fn a_brush_stroke_paints_once_and_undoes() {
    let mut h = with_document(200, 200);
    choose(&mut h, Tool::Brush);
    drag(&mut h, (40.0, 100.0), (160.0, 100.0));
    assert_eq!(pixel(&h, 100, 100), [0, 0, 0, 255]);
    assert_eq!(steps(&h), 1, "one stroke is one undo step");
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle(&mut h);
    assert_eq!(pixel(&h, 100, 100), [255; 4]);
}

#[test]
fn bucket_gradient_and_eyedropper_work() {
    let mut h = with_document(100, 100);
    h.state_mut().foreground = [200, 30, 30, 255];
    choose(&mut h, Tool::Fill);
    drag(&mut h, (50.0, 50.0), (50.0, 50.0));
    assert_eq!(pixel(&h, 5, 5), [200, 30, 30, 255]);

    h.state_mut().foreground = [0, 0, 0, 255];
    h.state_mut().background = [255, 255, 255, 255];
    choose(&mut h, Tool::Gradient);
    drag(&mut h, (0.0, 50.0), (99.0, 50.0));
    assert!(pixel(&h, 2, 50)[0] < 20 && pixel(&h, 97, 50)[0] > 235);

    choose(&mut h, Tool::Eyedropper);
    drag(&mut h, (97.0, 50.0), (97.0, 50.0));
    assert!(h.state().foreground[0] > 235);
}

#[test]
fn move_shifts_the_layer_and_arrows_nudge() {
    let mut h = with_document(100, 100);
    choose(&mut h, Tool::Move);
    drag(&mut h, (50.0, 50.0), (60.0, 55.0));
    let offset = |h: &App| {
        h.state()
            .tab()
            .unwrap()
            .doc
            .active_layer()
            .unwrap()
            .props
            .offset
    };
    assert_eq!(offset(&h), (10, 5));
    press_key(&mut h, Key::ArrowLeft);
    assert_eq!(offset(&h), (9, 5));
}

#[test]
fn crop_box_applies_with_enter() {
    let mut h = with_document(200, 160);
    choose(&mut h, Tool::Crop);
    drag(&mut h, (20.0, 30.0), (120.0, 110.0));
    press_key(&mut h, Key::Enter);
    let doc = &h.state().tab().unwrap().doc;
    assert_eq!((doc.width, doc.height), (100, 80));
}

#[test]
fn keys_choose_tools_and_resize_the_brush() {
    let mut h = with_document(50, 50);
    press_key(&mut h, Key::E);
    assert_eq!(h.state().tools.current, Tool::Eraser);
    press_key(&mut h, Key::G);
    assert_eq!(h.state().tools.current, Tool::Gradient);
    // Shift+letter cycles the tools that share a key; the plain key then
    // returns to the one last used.
    h.key_press_modifiers(egui::Modifiers::SHIFT, Key::G);
    settle(&mut h);
    assert_eq!(h.state().tools.current, Tool::Fill);
    press_key(&mut h, Key::B);
    press_key(&mut h, Key::G);
    assert_eq!(h.state().tools.current, Tool::Fill);
    press_key(&mut h, Key::B);
    let size = h.state().tools.options.brush.size;
    press_key(&mut h, Key::CloseBracket);
    assert!(h.state().tools.options.brush.size > size);
}

#[test]
fn every_tool_group_has_a_button_in_the_strip_of_a_small_window() {
    use egui_kittest::kittest::Queryable;
    let mut h = with_document(100, 100);
    settle(&mut h);
    let height = 860.0;
    for group in photogon::tools::groups::standard() {
        let tool = group.tools[0];
        let key = tool.key().map_or("", |k| k.name());
        let label = format!("{} ({key})", tool.full_name());
        let bottom = h.get_by_label(&label).rect().bottom();
        assert!(
            bottom <= height - 80.0,
            "{label} is below the window: {bottom}"
        );
    }
}
