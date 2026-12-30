//! The brush picker on a right click, Alt with the right button, and the
//! bracket keys.

#![allow(clippy::unwrap_used)]

mod common;

use common::mouse::{click_at, hold_drag, let_go, move_to};
use common::{App, choose, click, drag, frames, pixel, screen, settle, steps, with_document};
use egui::{Key, Modifiers, PointerButton, vec2};
use egui_kittest::kittest::Queryable;
use photogon::tools::Tool;
use photogon_core::paint::TipKind;

fn with_brush() -> App {
    let mut h = with_document(640, 420);
    choose(&mut h, Tool::Brush);
    let b = &mut h.state_mut().tools.options.brush;
    (b.size, b.hardness) = (20.0, 1.0);
    h
}

fn picker_open(h: &App) -> bool {
    h.state().tools.picker.is_some()
}

#[test]
fn a_right_click_opens_the_picker_and_a_tip_chosen_there_is_painted_with() {
    let mut h = with_brush();
    let at = screen(&h, 200.0, 100.0);
    click_at(&mut h, at, PointerButton::Secondary);
    assert!(picker_open(&h));
    assert!(h.query_all_by_label("Size:").count() > 0);
    assert!(h.query_all_by_label("Hardness:").count() > 0);
    click(&mut h, "Tip Dry brush");
    let o = &h.state().tools.options.brush;
    assert_eq!((o.tip, o.size), (TipKind::Sampled, 64.0));
    assert_eq!(h.state().brushes.chosen.as_deref(), Some("Dry brush"));
    h.key_press(Key::Escape);
    frames(&mut h);
    assert!(!picker_open(&h));
    drag(&mut h, (100.0, 300.0), (500.0, 300.0));
    let column: Vec<u8> = (265..335).map(|y| pixel(&h, 300, y)[0]).collect();
    let dark = column.iter().filter(|v| **v < 60).count();
    let light = column.iter().filter(|v| **v > 200).count();
    assert!(
        dark > 12 && light > 12,
        "streaks: {dark} dark, {light} light"
    );
}

#[test]
fn a_click_outside_closes_the_picker_without_painting() {
    let mut h = with_brush();
    let at = screen(&h, 200.0, 100.0);
    click_at(&mut h, at, PointerButton::Secondary);
    let away = screen(&h, 60.0, 380.0);
    click_at(&mut h, away, PointerButton::Primary);
    settle(&mut h);
    assert!(!picker_open(&h));
    assert_eq!(steps(&h), 0);
    // The next press paints again.
    drag(&mut h, (60.0, 380.0), (90.0, 380.0));
    assert_eq!(steps(&h), 1);
}

#[test]
fn every_brush_tool_has_the_picker_and_the_others_keep_their_menu() {
    let mut h = with_brush();
    let at = screen(&h, 200.0, 100.0);
    for tool in [
        Tool::Pencil,
        Tool::Eraser,
        Tool::Stamp,
        Tool::Heal,
        Tool::SpotHeal,
        Tool::Blur,
        Tool::Dodge,
        Tool::HistoryBrush,
    ] {
        choose(&mut h, tool);
        click_at(&mut h, at, PointerButton::Secondary);
        assert!(picker_open(&h), "{}", tool.label());
        h.key_press(Key::Escape);
        frames(&mut h);
        assert!(!picker_open(&h), "{}", tool.label());
    }
    choose(&mut h, Tool::RectSelect);
    click_at(&mut h, at, PointerButton::Secondary);
    assert!(!picker_open(&h));
    h.get_by_label("Modify Selection");
}

#[test]
fn the_button_in_the_bar_opens_the_same_picker() {
    let mut h = with_brush();
    click(&mut h, "Brush Picker");
    frames(&mut h);
    assert!(picker_open(&h));
    click(&mut h, "Brush Picker");
    frames(&mut h);
    assert!(!picker_open(&h));
}

#[test]
fn alt_and_a_right_drag_change_size_and_hardness_and_paint_nothing() {
    let mut h = with_brush();
    let zoom = h.state().tab().unwrap().view.scale();
    let from = screen(&h, 300.0, 200.0);
    let to = from + vec2(30.0, -100.0);
    hold_drag(&mut h, from, to, PointerButton::Secondary, Modifiers::ALT);
    assert!(h.state().tools.resizing.is_some());
    let b = h.state().tools.options.brush;
    let wanted = 20.0 + 60.0 / zoom;
    assert!((b.size - wanted).abs() <= 1.0, "{} not {wanted}", b.size);
    assert!(
        (b.hardness - 0.5).abs() < 0.02,
        "up is softer: {}",
        b.hardness
    );
    let_go(&mut h, to, PointerButton::Secondary);
    assert!(h.state().tools.resizing.is_none() && !picker_open(&h));
    assert_eq!(steps(&h), 0);
    // Left and down: smaller and harder.
    let to = from + vec2(-500.0, 300.0);
    hold_drag(&mut h, from, to, PointerButton::Secondary, Modifiers::ALT);
    let_go(&mut h, to, PointerButton::Secondary);
    let b = h.state().tools.options.brush;
    assert_eq!((b.size, b.hardness), (1.0, 1.0));
    move_to(&mut h, from);
}

#[test]
fn the_bracket_keys_take_photoshops_steps() {
    let mut h = with_brush();
    let press = |h: &mut App, key: Key, shift: bool| {
        let m = if shift {
            Modifiers::SHIFT
        } else {
            Modifiers::NONE
        };
        h.key_press_modifiers(m, key);
        h.step();
        let b = h.state().tools.options.brush;
        (b.size, b.hardness)
    };
    assert_eq!(press(&mut h, Key::CloseBracket, false).0, 30.0);
    assert_eq!(press(&mut h, Key::OpenBracket, false).0, 20.0);
    assert_eq!(press(&mut h, Key::OpenBracket, false).0, 10.0);
    assert_eq!(press(&mut h, Key::OpenBracket, false).0, 9.0);
    assert_eq!(press(&mut h, Key::OpenBracket, true).1, 0.75);
    assert_eq!(press(&mut h, Key::OpenBracket, true).1, 0.5);
    assert_eq!(press(&mut h, Key::CloseBracket, true).1, 0.75);
}
