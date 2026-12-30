//! Photoshop's default keys that the second audit (0.3 Phase 22) found missing.

#![allow(clippy::unwrap_used)]

mod common;

use common::{
    App, FixedPicker, choose, drag, pixel, run_command, settle, temp_path, with_document,
};
use egui::{Key, Modifiers};
use photogon::commands::Command as C;
use photogon::dialogs::Dialog;
use photogon::tools::Tool;
use photogon_core::blend::BlendMode;
use photogon_core::doc::Script;
use photogon_core::paint::{Place, Tonal};

const CTRL_SHIFT: Modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);
const CTRL_ALT: Modifiers = Modifiers::COMMAND.plus(Modifiers::ALT);
const ALL: Modifiers = CTRL_ALT.plus(Modifiers::SHIFT);
const ALT_SHIFT: Modifiers = Modifiers::ALT.plus(Modifiers::SHIFT);

fn press(h: &mut App, held: Modifiers, key: Key) {
    h.key_press_modifiers(held, key);
    settle(h);
}

/// A new layer with a red square from 20 to 40.
fn with_square() -> App {
    let mut h = with_document(80, 60);
    run_command(&mut h, C::NewLayer);
    h.state_mut().foreground = [200, 0, 0, 255];
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (20.0, 20.0), (40.0, 40.0));
    run_command(&mut h, C::FillForeground);
    run_command(&mut h, C::Deselect);
    h
}

fn layer(h: &App) -> &photogon_core::Layer {
    h.state().tab().unwrap().doc.active_layer().unwrap()
}

#[test]
fn shift_alt_and_a_letter_choose_the_blend_mode() {
    let mut h = with_square();
    choose(&mut h, Tool::Move);
    press(&mut h, ALT_SHIFT, Key::M);
    assert_eq!(layer(&h).props.blend, BlendMode::Multiply);
    press(&mut h, ALT_SHIFT, Key::Y);
    assert_eq!(layer(&h).props.blend, BlendMode::Luminosity);
    choose(&mut h, Tool::Brush);
    press(&mut h, ALT_SHIFT, Key::S);
    let brush = |h: &App| h.state().tools.options.brush;
    assert_eq!(brush(&h).blend, BlendMode::Screen);
    assert_eq!(layer(&h).props.blend, BlendMode::Luminosity, "left alone");
    press(&mut h, ALT_SHIFT, Key::N);
    press(&mut h, ALT_SHIFT, Key::P);
    assert!(brush(&h).build_up, "P is the airbrush");
    choose(&mut h, Tool::Dodge);
    press(&mut h, ALT_SHIFT, Key::H);
    assert_eq!(h.state().tools.options.touch.range, Tonal::Highlights);
    choose(&mut h, Tool::Sponge);
    press(&mut h, ALT_SHIFT, Key::S);
    assert!(h.state().tools.options.touch.saturate);
}

#[test]
fn a_brush_can_paint_behind_and_clear() {
    let mut h = with_square();
    choose(&mut h, Tool::Brush);
    h.state_mut().tools.options.brush.size = 10.0;
    h.state_mut().tools.options.brush.hardness = 1.0;
    h.state_mut().foreground = [0, 0, 200, 255];
    press(&mut h, ALT_SHIFT, Key::Q);
    assert_eq!(h.state().tools.options.brush.place, Place::Behind);
    drag(&mut h, (10.0, 30.0), (60.0, 30.0));
    assert_eq!(
        pixel(&h, 30, 30),
        [200, 0, 0, 255],
        "the square is in front"
    );
    assert_eq!(pixel(&h, 50, 30), [0, 0, 200, 255]);
    press(&mut h, ALT_SHIFT, Key::R);
    drag(&mut h, (30.0, 30.0), (50.0, 30.0));
    let cleared = layer(&h).read_canvas8(photogon_core::IRect::new(40, 30, 1, 1));
    assert_eq!(cleared[0][3], 0);
    let state = h.state_mut();
    let tab = state.tab_mut().unwrap();
    tab.doc.active_layer_mut().unwrap().props.locks.transparency = true;
    let steps = common::steps(&h);
    drag(&mut h, (10.0, 10.0), (20.0, 10.0));
    assert_eq!(common::steps(&h), steps, "nowhere to paint, and it says so");
    press(&mut h, ALT_SHIFT, Key::N);
    assert_eq!(h.state().tools.options.brush.place, Place::Over);
}

#[test]
fn two_number_keys_are_one_opacity() {
    let mut h = with_square();
    choose(&mut h, Tool::Move);
    let steps = common::steps(&h);
    h.key_press(Key::Num4);
    h.step();
    h.key_press(Key::Num5);
    settle(&mut h);
    assert!((layer(&h).props.opacity - 0.45).abs() < 1e-4);
    assert_eq!(common::steps(&h), steps + 1, "one step in the history");
    choose(&mut h, Tool::Gradient);
    h.key_press(Key::Num3);
    settle(&mut h);
    assert!((h.state().tools.options.gradient_opacity - 0.3).abs() < 1e-4);
    choose(&mut h, Tool::Brush);
    h.state_mut().tools.options.brush.build_up = true;
    h.state_mut().tools.digit = None;
    h.key_press(Key::Num2);
    settle(&mut h);
    let brush = h.state().tools.options.brush;
    assert!((brush.flow - 0.2).abs() < 1e-4, "flow with the airbrush");
    assert_eq!(brush.opacity, 1.0);
}

#[test]
fn a_held_letter_lends_its_tool() {
    let mut h = with_square();
    choose(&mut h, Tool::Brush);
    h.key_down(Key::E);
    h.step();
    assert_eq!(h.state().tools.current, Tool::Eraser);
    drag(&mut h, (22.0, 30.0), (30.0, 30.0));
    h.key_up(Key::E);
    settle(&mut h);
    assert_eq!(h.state().tools.current, Tool::Brush, "given back");
    h.key_press(Key::E);
    settle(&mut h);
    assert_eq!(h.state().tools.current, Tool::Eraser, "a tap chooses it");
}

#[test]
fn page_keys_move_the_view_and_dots_go_through_the_brushes() {
    let mut h = with_square();
    let at = |h: &App| h.state().tab().unwrap().view;
    for _ in 0..9 {
        run_command(&mut h, C::ZoomIn);
    }
    let before = at(&h).center.y;
    press(&mut h, Modifiers::NONE, Key::PageDown);
    assert!(at(&h).center.y > before);
    press(&mut h, Modifiers::NONE, Key::Home);
    let corner = at(&h).to_screen(egui::Pos2::ZERO);
    assert!((corner - at(&h).area.min).length() < 1.5, "{corner:?}");
    choose(&mut h, Tool::Brush);
    press(&mut h, Modifiers::SHIFT, Key::Comma);
    let first = h.state().brushes.chosen.clone().unwrap();
    press(&mut h, Modifiers::NONE, Key::Period);
    let second = h.state().brushes.chosen.clone().unwrap();
    assert_ne!(first, second);
    press(&mut h, Modifiers::NONE, Key::Comma);
    assert_eq!(h.state().brushes.chosen, Some(first));
}

#[test]
fn a_copy_can_be_transformed_and_cancelling_takes_it_away() {
    let mut h = with_square();
    choose(&mut h, Tool::Move);
    let layers = |h: &App| h.state().tab().unwrap().doc.layers().count();
    let before = layers(&h);
    press(&mut h, CTRL_ALT, Key::T);
    assert!(h.state().transform.is_some());
    assert_eq!(layers(&h), before + 1);
    press(&mut h, Modifiers::NONE, Key::Escape);
    assert_eq!(layers(&h), before);
}

#[test]
fn the_other_menu_keys_are_there() {
    let mut h = with_square();
    choose(&mut h, Tool::Move);
    press(&mut h, Modifiers::COMMAND, Key::Slash);
    assert!(layer(&h).props.locks.all());
    press(&mut h, Modifiers::COMMAND, Key::Slash);
    assert!(!layer(&h).props.locks.all());
    press(&mut h, Modifiers::COMMAND, Key::A);
    press(&mut h, Modifiers::SHIFT, Key::F7);
    press(&mut h, ALL, Key::B);
    assert!(matches!(h.state().dialog, Some(Dialog::Effect(_))));
    h.state_mut().dialog = None;
    h.state_mut().cancel_preview();
    press(&mut h, Modifiers::NONE, Key::F1);
    assert!(matches!(h.state().dialog, Some(Dialog::Palette(_))));
    h.state_mut().dialog = None;
    for (command, held, key) in [
        (C::LensCorrection, CTRL_SHIFT, Key::R),
        (C::AdaptiveWideAngle, ALL, Key::A),
        (C::ZoomActual, CTRL_ALT, Key::Num0),
        (C::Cut, Modifiers::NONE, Key::F2),
        (C::Paste, Modifiers::NONE, Key::F4),
        (C::PreviousScreenMode, Modifiers::SHIFT, Key::F),
    ] {
        let wanted = egui::KeyboardShortcut::new(held, key);
        assert!(command.shortcuts().contains(&wanted), "{command:?}");
    }
}

#[test]
fn history_fills_and_a_layer_is_exported_alone() {
    let mut h = with_document(80, 60);
    h.state_mut().foreground = [0, 120, 0, 255];
    run_command(&mut h, C::FillForeground);
    press(&mut h, CTRL_ALT, Key::Backspace);
    assert_eq!(pixel(&h, 5, 5), [255; 4], "as it was opened");
    let mut h = with_square();
    let path = temp_path("one-layer.png");
    h.state_mut().picker = Box::new(FixedPicker(path.clone()));
    press(&mut h, CTRL_SHIFT, Key::Quote);
    let made = photogon_core::io::open(&path).unwrap().doc;
    std::fs::remove_file(&path).ok();
    assert_eq!((made.width, made.height), (20, 20), "trimmed");
    press(&mut h, ALL, Key::Quote);
    let Some(Dialog::ToFiles(d)) = &h.state().dialog else {
        panic!("Export As for layers");
    };
    assert_eq!(h.state().tab().unwrap().doc.parts(d.what.clone()).len(), 1);
}

#[test]
fn typing_keys_set_the_style() {
    let mut h = with_document(200, 120);
    choose(&mut h, Tool::Text);
    common::click_apart(&mut h, (20.0, 60.0));
    h.event(egui::Event::Text("abc".into()));
    settle(&mut h);
    press(&mut h, Modifiers::COMMAND, Key::A);
    press(&mut h, CTRL_SHIFT, Key::Equals);
    let style = |h: &App| {
        let photogon_core::LayerKind::Text(spec) = &layer(h).props.kind else {
            panic!("not text");
        };
        spec.style_at(1)
    };
    assert_eq!(style(&h).script, Some(Script::Super));
    press(&mut h, CTRL_ALT, Key::ArrowRight);
    assert_eq!(style(&h).tracking, Some(100.0));
    press(&mut h, CTRL_SHIFT, Key::Q);
    assert_eq!(style(&h).tracking, Some(0.0));
}
