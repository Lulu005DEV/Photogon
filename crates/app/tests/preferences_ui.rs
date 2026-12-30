//! Preferences: its pages, OK and Cancel, and that each switch does something.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, click, drag, frames, run_command, screen, settle, temp_path, with_document};
use egui::{Event, Modifiers, MouseWheelUnit, vec2};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::dialogs::{Dialog, PrefsPage};
use photogon::history_log::Detail;
use photogon::settings::view::{CHECKER_COLORS, CheckerSize};
use photogon_core::LayerKind;
use photogon_core::units::Unit;

fn open(h: &mut App, page: PrefsPage) {
    h.state_mut().open_preferences(page);
    frames(h);
}

#[test]
fn every_page_opens_from_the_list() {
    let mut h = with_document(100, 80);
    run_command(&mut h, Command::Preferences);
    frames(&mut h);
    for (page, name) in PrefsPage::ALL {
        // Some menus have the same names; the dialog comes last.
        let all = h.get_all_by_role_and_label(egui::Role::Button, name);
        all.last().unwrap().click();
        frames(&mut h);
        let Some(Dialog::Preferences(p)) = &h.state().dialog else {
            panic!("closed on {name}");
        };
        assert_eq!(p.page, page);
    }
}

#[test]
fn cancel_puts_everything_back_and_ok_keeps_it() {
    let mut h = with_document(100, 80);
    h.state_mut().settings.look.task_bar = false;
    for (button, kept) in [("Cancel", false), ("OK", true)] {
        open(&mut h, PrefsPage::Interface);
        click(&mut h, "Contextual Task Bar");
        assert!(h.state().settings.look.task_bar, "it shows at once");
        click(&mut h, button);
        assert!(h.state().dialog.is_none());
        assert_eq!(h.state().settings.look.task_bar, kept, "{button}");
    }
}

fn wheel(h: &mut App, by: f32) {
    let at = screen(h, 50.0, 40.0);
    h.input_mut().events.push(Event::PointerMoved(at));
    h.step();
    h.input_mut().events.push(Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: vec2(0.0, by),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    });
    settle(h);
    h.run_steps(20);
}

#[test]
fn the_tools_page_changes_the_wheel_and_overscroll() {
    let mut h = with_document(200, 150);
    let view = |h: &App| h.state().tab().unwrap().view;
    let (zoom, center) = (view(&h).zoom, view(&h).center);
    wheel(&mut h, 60.0);
    assert_eq!(view(&h).zoom, zoom);
    let now = view(&h).center;
    assert!(
        (now - center).length() < 1e-3,
        "it fits, so it stays centered"
    );
    open(&mut h, PrefsPage::Tools);
    click(&mut h, "Overscroll");
    click(&mut h, "OK");
    wheel(&mut h, 60.0);
    assert_eq!(view(&h).zoom, zoom);
    assert_ne!(view(&h).center, center, "the wheel scrolls");
    open(&mut h, PrefsPage::Tools);
    click(&mut h, "Zoom with Scroll Wheel");
    click(&mut h, "OK");
    wheel(&mut h, 60.0);
    assert!(view(&h).zoom > zoom);
}

#[test]
fn animated_zoom_glides_and_can_be_turned_off() {
    let mut h = with_document(200, 150);
    let ctx = h.ctx.clone();
    let zoom = |h: &App| h.state().tab().unwrap().view.zoom;
    let from = zoom(&h);
    h.state_mut().run(&ctx, Command::ZoomIn);
    h.step();
    h.step();
    let part = zoom(&h);
    settle(&mut h);
    let to = zoom(&h);
    assert!(from < part && part < to, "{from} {part} {to}");
    h.state_mut().settings.view.animated_zoom = false;
    h.state_mut().run(&ctx, Command::ZoomOut);
    assert_eq!(zoom(&h), from);
}

#[test]
fn the_checkerboard_and_the_size_unit_follow_preferences() {
    let mut h = with_document(200, 150);
    open(&mut h, PrefsPage::Transparency);
    h.get_by_role_and_label(egui::Role::ComboBox, "Grid Size")
        .click();
    frames(&mut h);
    click(&mut h, "Large");
    h.get_by_role_and_label(egui::Role::ComboBox, "Grid Colors")
        .click();
    frames(&mut h);
    click(&mut h, "Dark");
    click(&mut h, "OK");
    assert_eq!(h.state().settings.view.checker_size, CheckerSize::Large);
    assert_eq!(h.state().settings.view.checker_colors, CHECKER_COLORS[2].1);
    assert_eq!(h.state().checker.square, 16.0);
    h.state_mut().settings.view.dialog_unit = Unit::Inches;
    run_command(&mut h, Command::New);
    let Some(Dialog::New(d)) = &h.state().dialog else {
        panic!("New did not open");
    };
    assert_eq!(d.unit, Unit::Inches);
    assert!((d.width - 1920.0 / 72.0).abs() < 1e-6);
}

#[test]
fn smart_quotes_curl_while_typing_and_can_be_turned_off() {
    let mut h = with_document(400, 200);
    let text = |h: &App| match &h
        .state()
        .tab()
        .unwrap()
        .doc
        .active_layer()
        .unwrap()
        .props
        .kind
    {
        LayerKind::Text(spec) => spec.text.clone(),
        _ => String::new(),
    };
    common::text_layer(&mut h, (40.0, 60.0), "\"it's\"");
    assert_eq!(text(&h), "\u{201c}it\u{2019}s\u{201d}");
    h.state_mut().settings.view.smart_quotes = false;
    common::text_layer(&mut h, (40.0, 150.0), "\"it's\"");
    assert_eq!(text(&h), "\"it's\"");
}

#[test]
fn open_recent_keeps_as_many_files_as_it_is_told_to() {
    let mut h = with_document(100, 80);
    for i in 0..30 {
        h.state_mut().remember_file(&temp_path(&format!("{i}.png")));
    }
    assert_eq!(h.state().settings.recent.len(), 20);
    h.state_mut().settings.view.recent_max = 3;
    h.state_mut().remember_file(&temp_path("last.png"));
    assert_eq!(h.state().settings.recent.len(), 3);
}

#[test]
fn the_history_log_writes_down_what_was_done() {
    let file = temp_path("history-log.txt");
    let _ = std::fs::remove_file(&file);
    let mut h = with_document(100, 80);
    let log = &mut h.state_mut().settings.history_log;
    (log.detail, log.file) = (Detail::Concise, Some(file.clone()));
    frames(&mut h);
    common::choose(&mut h, photogon::tools::Tool::Brush);
    drag(&mut h, (10.0, 10.0), (50.0, 40.0));
    run_command(&mut h, Command::Undo);
    frames(&mut h);
    let text = std::fs::read_to_string(&file).unwrap();
    let said: Vec<&str> = text.lines().filter_map(|l| l.split('\t').nth(2)).collect();
    assert_eq!(
        said,
        ["opened", "Brush Tool", "went back to step 0"],
        "{text}"
    );
    h.state_mut().settings.history_log.detail = Detail::Off;
    drag(&mut h, (10.0, 10.0), (50.0, 40.0));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
}
