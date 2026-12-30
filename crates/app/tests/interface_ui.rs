//! Screen modes, hidden panels, Quick Compare, interface size and the
//!

#![allow(clippy::unwrap_used)]

mod common;

use common::{choose, drag, drag_screen, frames, settle, with_document};
use egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::tools::Tool;
use photogon::workspace::screen::ScreenMode;

fn press(h: &mut common::App, key: Key) {
    h.key_press(key);
    frames(h);
}

#[test]
fn f_cycles_the_screen_modes_and_full_screen_drops_the_menu_bar() {
    let mut h = with_document(40, 30);
    frames(&mut h);
    assert!(h.query_by_label("File").is_some());
    press(&mut h, Key::F);
    assert_eq!(h.state().workspace.screen.mode, ScreenMode::FullWithMenus);
    assert!(h.query_by_label("File").is_some(), "the menu bar stays");
    press(&mut h, Key::F);
    assert_eq!(h.state().workspace.screen.mode, ScreenMode::Full);
    assert!(h.query_by_label("File").is_none(), "the menu bar goes");
    press(&mut h, Key::F);
    assert_eq!(h.state().workspace.screen.mode, ScreenMode::Standard);
    assert!(h.query_by_label("File").is_some());
}

#[test]
fn escape_leaves_full_screen_when_nothing_else_is_going_on() {
    let mut h = with_document(40, 30);
    run(&mut h, Command::ScreenFull);
    assert_eq!(h.state().workspace.screen.mode, ScreenMode::Full);
    press(&mut h, Key::Escape);
    assert_eq!(h.state().workspace.screen.mode, ScreenMode::Standard);
}

#[test]
fn tab_hides_tools_options_and_panels_and_brings_them_back() {
    let mut h = with_document(40, 30);
    frames(&mut h);
    assert!(h.query_by_label("Layers panel").is_some());
    assert!(h.query_by_label("Foreground color").is_some());
    press(&mut h, Key::Tab);
    assert!(
        h.query_by_label("Layers panel").is_none(),
        "the panels are hidden"
    );
    assert!(
        h.query_by_label("Foreground color").is_none(),
        "so is the tool strip"
    );
    assert!(h.query_by_label("File").is_some(), "the menu bar stays");
    press(&mut h, Key::Tab);
    assert!(h.query_by_label("Layers panel").is_some());
    assert!(h.query_by_label("Foreground color").is_some());
}

#[test]
fn shift_tab_hides_only_the_panels() {
    let mut h = with_document(40, 30);
    frames(&mut h);
    h.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
    frames(&mut h);
    assert!(h.query_by_label("Layers panel").is_none());
    assert!(
        h.query_by_label("Foreground color").is_some(),
        "the tool strip stays"
    );
}

#[test]
fn the_full_screen_command_asks_the_window_system_for_full_screen() {
    let mut h = with_document(40, 30);
    let ctx = h.ctx.clone();
    h.state_mut().run(&ctx, Command::ScreenFullMenus);
    h.step();
    let asked = h.output().viewport_output.values().any(|v| {
        v.commands
            .iter()
            .any(|c| matches!(c, egui::ViewportCommand::Fullscreen(true)))
    });
    assert!(asked, "the viewport was told to go full screen");
}

#[test]
fn quick_compare_shows_the_opened_picture_beside_the_current_one() {
    let mut h = with_document(100, 80);
    frames(&mut h);
    assert!(h.state().workspace.compare.is_none());
    run(&mut h, Command::QuickCompare);
    settle(&mut h);
    frames(&mut h);
    let c = h.state().workspace.compare.as_ref().unwrap();
    assert!(c.cache.tile_count() > 0, "the before picture was drawn");
    assert!(h.query_by_label("Quick Compare divider").is_some());
    run(&mut h, Command::QuickCompare);
    assert!(
        h.state().workspace.compare.is_none(),
        "the same command turns it off"
    );
}

#[test]
fn the_compare_divider_can_be_dragged() {
    let mut h = with_document(100, 80);
    run(&mut h, Command::QuickCompare);
    frames(&mut h);
    let before = h.state().workspace.compare.as_ref().unwrap().split;
    let node = h.get_by_label("Quick Compare divider");
    let at = node.rect().center();
    drag_screen(&mut h, at, at - egui::vec2(150.0, 0.0));
    frames(&mut h);
    let after = h.state().workspace.compare.as_ref().unwrap().split;
    assert!(
        after < before - 0.05,
        "the divider moved left: {before} -> {after}"
    );
}

#[test]
fn editing_waits_while_quick_compare_is_on() {
    let mut h = with_document(100, 80);
    choose(&mut h, Tool::Brush);
    frames(&mut h);
    run(&mut h, Command::QuickCompare);
    frames(&mut h);
    drag(&mut h, (20.0, 40.0), (80.0, 40.0));
    assert_eq!(common::pixel(&h, 50, 40), [255; 4], "nothing was painted");
    run(&mut h, Command::QuickCompare);
    frames(&mut h);
    drag(&mut h, (20.0, 40.0), (80.0, 40.0));
    settle(&mut h);
    assert_ne!(
        common::pixel(&h, 50, 40),
        [255; 4],
        "painting works once it is off"
    );
}

#[test]
fn the_interface_size_steps_stays_in_range_and_resets() {
    let mut h = with_document(40, 30);
    run(&mut h, Command::UiLarger);
    run(&mut h, Command::UiLarger);
    frames(&mut h);
    assert!((h.state().settings.ui_scale - 1.25).abs() < 1e-4);
    assert!((h.ctx.zoom_factor() - 1.25).abs() < 1e-4, "egui is told");
    run(&mut h, Command::UiReset);
    frames(&mut h);
    assert!((h.ctx.zoom_factor() - 1.0).abs() < 1e-4);
    for _ in 0..20 {
        run(&mut h, Command::UiSmaller);
    }
    assert!(
        (h.state().settings.ui_scale - 0.75).abs() < 1e-4,
        "it stops at 75%"
    );
    assert!(
        !Command::UiSmaller.enabled(h.state()),
        "and the menu item grays out"
    );
}

#[test]
fn a_damaged_interface_size_in_the_settings_file_is_repaired() {
    for bad in [f32::NAN, f32::INFINITY, 0.0, 99.0] {
        let s = photogon::settings::Settings {
            ui_scale: bad,
            ..Default::default()
        };
        let s = s.sanitised();
        assert!(
            (0.75..=2.0).contains(&s.ui_scale),
            "{bad} became {}",
            s.ui_scale
        );
    }
}

fn run(h: &mut common::App, command: Command) {
    common::run_command(h, command);
}
