//! Ways of working that follow Photoshop more closely since 0.3.5: the
//! question about merging before another mode, HDR Toning on the way from 32
//! bits, text started on a path, strokes of Remove that wait, and names.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, click_apart, drag, frames, pixel, run_command, settle, with_document};
use egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::dialogs::Dialog;
use photogon::tools::Tool;
use photogon_core::mode::ColorMode;
use photogon_core::{Depth, Document, LayerKind, select};

fn click(h: &mut App, label: &str) {
    h.get_by_label(label).click();
    settle(h);
}

fn layers(h: &App) -> usize {
    h.state().tab().unwrap().doc.layer_count()
}

fn mode(h: &App) -> ColorMode {
    h.state().tab().unwrap().doc.info.mode.clone()
}

#[test]
fn another_mode_asks_about_merging_only_with_several_layers() {
    let mut h = with_document(60, 40);
    run_command(&mut h, Command::ModeCmyk);
    assert_eq!(mode(&h), ColorMode::Cmyk, "one layer: no question");
    run_command(&mut h, Command::NewLayer);
    run_command(&mut h, Command::ModeLab);
    assert!(matches!(h.state().dialog, Some(Dialog::MergeFirst(_))));
    click(&mut h, "Cancel");
    assert_eq!((mode(&h), layers(&h)), (ColorMode::Cmyk, 2));
    run_command(&mut h, Command::ModeLab);
    click(&mut h, "Don't Merge");
    assert_eq!((mode(&h), layers(&h)), (ColorMode::Lab, 2));
    run_command(&mut h, Command::ModeRgb);
    click(&mut h, "Merge");
    assert_eq!((mode(&h), layers(&h)), (ColorMode::Rgb, 1));
    run_command(&mut h, Command::Undo);
    assert_eq!((mode(&h), layers(&h)), (ColorMode::Lab, 2), "one step");
}

#[test]
fn some_modes_are_reached_through_grayscale() {
    let mut h = with_document(60, 40);
    let on = |h: &App, c: Command| c.enabled(h.state());
    assert!(!on(&h, Command::ModeBitmap) && !on(&h, Command::ModeDuotone));
    assert!(on(&h, Command::ModeIndexed));
    run_command(&mut h, Command::ModeSixteen);
    assert!(
        !on(&h, Command::ModeIndexed),
        "a table of colors has 8 bits"
    );
    run_command(&mut h, Command::ModeEight);
    run_command(&mut h, Command::ModeGray);
    assert!(on(&h, Command::ModeBitmap) && on(&h, Command::ModeDuotone));
    assert!(on(&h, Command::ModeIndexed));
}

#[test]
fn fewer_than_32_bits_come_by_way_of_hdr_toning() {
    let mut h = with_document(60, 40);
    run_command(&mut h, Command::ModeFloat);
    let steps = h.state().tab().unwrap().history.applied();
    run_command(&mut h, Command::ModeEight);
    let toning = matches!(&h.state().dialog, Some(Dialog::Effect(d)) if d.title == "HDR Toning");
    assert!(toning);
    click(&mut h, "Cancel");
    assert_eq!(h.state().tab().unwrap().doc.depth, Depth::Float);
    run_command(&mut h, Command::ModeEight);
    click(&mut h, "OK");
    let tab = h.state().tab().unwrap();
    assert_eq!(tab.doc.depth, Depth::Eight);
    assert_eq!(tab.history.applied(), steps + 1);
}

/// A line drawn with the Pen from 40, 100 to 260, 60.
fn with_path() -> App {
    let mut h = with_document(300, 200);
    choose(&mut h, Tool::Pen);
    for p in [(40.0, 100.0), (260.0, 60.0)] {
        click_apart(&mut h, p);
    }
    h
}

#[test]
fn a_click_on_the_path_with_the_type_tool_starts_text_along_it() {
    let mut h = with_path();
    choose(&mut h, Tool::Text);
    h.state_mut().settings.placeholder.fill = false;
    click_apart(&mut h, (150.0, 80.0));
    settle(&mut h);
    let spec = |h: &App| {
        let doc = &h.state().tab().unwrap().doc;
        match &doc.active_layer().unwrap().props.kind {
            LayerKind::Text(t) => (**t).clone(),
            other => panic!("text, not {other:?}"),
        }
    };
    let line = spec(&h).on_path.expect("on the path");
    assert!((90.0..135.0).contains(&line.start), "{}", line.start);
    // Beside the path it is ordinary text.
    let mut h = with_path();
    choose(&mut h, Tool::Text);
    click_apart(&mut h, (150.0, 150.0));
    settle(&mut h);
    assert!(spec(&h).on_path.is_none());
}

#[test]
fn strokes_of_remove_wait_for_enter_when_told_to() {
    let mut h = with_document(200, 160);
    run_command(&mut h, Command::Deselect);
    h.state_mut().foreground = [20, 20, 20, 255];
    h.state_mut().tools.options.brush.size = 12.0;
    choose(&mut h, Tool::Brush);
    drag(&mut h, (60.0, 80.0), (62.0, 80.0));
    assert!(pixel(&h, 60, 80)[0] < 60);
    h.state_mut().tools.options.touch.remove_each = false;
    h.state_mut().settings.models.ask = false;
    choose(&mut h, Tool::Remove);
    drag(&mut h, (52.0, 80.0), (72.0, 80.0));
    settle(&mut h);
    assert!(pixel(&h, 60, 80)[0] < 60, "it waits");
    assert!(h.state().tools.marked.is_some());
    h.key_press(Key::Enter);
    settle(&mut h);
    frames(&mut h);
    assert!(pixel(&h, 60, 80)[0] > 200, "{:?}", pixel(&h, 60, 80));
    assert!(h.state().tools.marked.is_none());
    drag(&mut h, (100.0, 80.0), (120.0, 80.0));
    h.key_press(Key::Escape);
    h.step();
    assert!(h.state().tools.marked.is_none(), "Escape forgets it");
}

#[test]
fn letters_and_names_are_the_usual_ones() {
    let mut h = with_document(60, 40);
    for (key, tool) in [
        (Key::W, Tool::ObjectSelect),
        (Key::A, Tool::PathSelect),
        (Key::K, Tool::Frame),
    ] {
        h.key_press(key);
        h.step();
        assert_eq!(h.state().tools.current, tool, "{key:?}");
    }
    h.key_press_modifiers(Modifiers::SHIFT, Key::K);
    h.step();
    assert_eq!(h.state().tools.current, Tool::AdjustBrush);
    run_command(&mut h, Command::StampVisible);
    let doc = &h.state().tab().unwrap().doc;
    assert!(doc.active_layer().unwrap().props.name.starts_with("Layer"));
}

#[test]
fn the_search_finds_what_only_a_panel_menu_has() {
    let mut h = with_path();
    run_command(&mut h, Command::CommandSearch);
    h.step();
    h.event(egui::Event::Text("stroke path".into()));
    frames(&mut h);
    h.get_by_label("Stroke Path… (Paths panel)");
    h.key_press(Key::Enter);
    settle(&mut h);
    assert!(matches!(h.state().dialog, Some(Dialog::Path(_))));
}

#[test]
fn print_says_what_to_do_instead() {
    let mut h = with_document(60, 40);
    h.key_press_modifiers(Modifiers::COMMAND, Key::P);
    settle(&mut h);
    let told = matches!(&h.state().dialog, Some(Dialog::Message { title, .. }) if title == "Print");
    assert!(told);
}

#[test]
fn the_first_number_of_a_window_takes_what_is_typed() {
    let mut h = with_document(60, 40);
    run_command(&mut h, Command::CanvasSize);
    frames(&mut h);
    h.event(egui::Event::Text("90".into()));
    frames(&mut h);
    h.key_press(Key::Enter);
    settle(&mut h);
    assert_eq!(h.state().tab().unwrap().doc.width, 90);
}

#[test]
fn keys_pressed_during_long_work_are_followed_afterwards() {
    let mut h = with_document(60, 40);
    let ctx = h.ctx.clone();
    let select = |doc: &mut Document| {
        std::thread::sleep(std::time::Duration::from_millis(150));
        select::select_all(doc);
        true
    };
    h.state_mut().edit_job(&ctx, "Object selection", select);
    h.step();
    assert!(h.state().jobs.is_busy());
    h.key_press_modifiers(Modifiers::COMMAND, Key::D);
    h.step();
    assert!(h.state().jobs.is_busy(), "it still goes on");
    settle(&mut h);
    let steps = |h: &App| h.state().tab().unwrap().history.applied();
    assert!(h.state().tab().unwrap().doc.selection.is_none());
    assert_eq!(steps(&h), 2, "it was selected and let go");
}
