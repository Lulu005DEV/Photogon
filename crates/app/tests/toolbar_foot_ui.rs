//! The double arrow, the Quick Mask and Screen Mode buttons, and the tool
//! Photogon starts with.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, frames, with_document};
use egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use photogon::tools::Tool;

fn current(h: &App) -> Tool {
    h.state().tools.current
}

fn press(h: &mut App, key: Key, modifiers: Modifiers) {
    h.key_press_modifiers(modifiers, key);
    frames(h);
}

#[test]
fn the_double_arrow_switches_between_two_columns_and_one() {
    let mut h = with_document(100, 100);
    frames(&mut h);
    h.get_by_label("Show the tools in one column").click();
    frames(&mut h);
    assert!(h.state().settings.toolbar.one_column);
    // Everything under the tools is still inside the narrow strip.
    for name in [
        "Foreground color",
        "Background color",
        "Swap foreground and background (X)",
        "Default foreground and background (D)",
        "Edit in Quick Mask (Q)",
    ] {
        let rect = h.get_by_label(name).rect();
        assert!(
            rect.left() >= 0.0 && rect.right() <= 46.0,
            "{name}: {rect:?}"
        );
    }
    h.get_by_label("Show the tools in two columns").click();
    frames(&mut h);
    assert!(!h.state().settings.toolbar.one_column);
}

#[test]
fn the_quick_mask_button_switches_it_and_a_double_click_opens_the_options() {
    let mut h = with_document(100, 100);
    frames(&mut h);
    let on = |h: &App| h.state().tab().unwrap().proof.aids.quick_mask;
    h.get_by_label("Edit in Quick Mask (Q)").click();
    frames(&mut h);
    assert!(on(&h));
    h.run_steps(40);
    h.get_by_label("Leave Quick Mask (Q)").click();
    frames(&mut h);
    assert!(!on(&h));
    h.run_steps(40);
    let at = h.get_by_label("Edit in Quick Mask (Q)").rect().center();
    common::mouse::click_at(&mut h, at, egui::PointerButton::Primary);
    common::mouse::click_at(&mut h, at, egui::PointerButton::Primary);
    assert!(on(&h));
    h.get_by_label("Selected Areas").click();
    frames(&mut h);
    assert!(h.state().settings.view.quick_mask.selected);
    h.get_by_role_and_label(egui::Role::Button, "OK").click();
    frames(&mut h);
    assert!(h.state().dialog.is_none());
    assert!(h.state().tab().unwrap().proof.aids.quick_look.selected);
}

#[test]
fn with_selected_areas_black_paints_into_the_selection() {
    let mut h = with_document(640, 420);
    common::choose(&mut h, Tool::RectSelect);
    common::drag(&mut h, (10.0, 10.0), (60.0, 60.0));
    h.state_mut().settings.view.quick_mask.selected = true;
    common::run_command(&mut h, photogon::commands::Command::QuickMask);
    common::choose(&mut h, Tool::Brush);
    h.state_mut().tools.options.brush.size = 40.0;
    common::drag(&mut h, (300.0, 200.0), (340.0, 200.0));
    common::run_command(&mut h, photogon::commands::Command::QuickMask);
    let doc = &h.state().tab().unwrap().doc;
    let selection = doc.selection.as_ref().unwrap();
    assert_eq!(selection.get(320, 200), 255);
    assert_eq!((selection.get(30, 30), selection.get(200, 300)), (255, 0));
}

#[test]
fn the_screen_mode_button_steps_through_the_modes_and_lists_them() {
    use photogon::workspace::screen::ScreenMode;
    let mut h = with_document(100, 100);
    frames(&mut h);
    let label = |m: ScreenMode| format!("Change Screen Mode (F): {}", m.label());
    h.get_by_label(&label(ScreenMode::Standard)).click();
    frames(&mut h);
    assert_eq!(h.state().workspace.screen.mode, ScreenMode::FullWithMenus);
    h.get_by_label(&label(ScreenMode::FullWithMenus))
        .click_secondary();
    frames(&mut h);
    h.get_by_label("Standard Screen Mode").click();
    frames(&mut h);
    assert_eq!(h.state().workspace.screen.mode, ScreenMode::Standard);
}

#[test]
fn move_is_selected_at_first_and_the_groups_start_as_in_photoshop() {
    let mut h = with_document(100, 100);
    frames(&mut h);
    assert_eq!(current(&h), Tool::Move);
    assert!(h.query_by_label("Gradient Tool (G)").is_some());
    assert!(h.query_by_label("Spot Healing Brush Tool (J)").is_some());
    press(&mut h, Key::J, Modifiers::NONE);
    assert_eq!(current(&h), Tool::SpotHeal);
    press(&mut h, Key::G, Modifiers::NONE);
    assert_eq!(current(&h), Tool::Gradient);
}

#[test]
fn one_column_shows_every_group_in_a_low_window() {
    let mut h: App = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1024.0, 640.0))
        .with_step_dt(1.0 / 60.0)
        .build_eframe(|cc| photogon::PhotogonApp::with_config(&cc.egui_ctx, None));
    let doc = photogon_core::Document::new(100, 100, Some([255; 4]));
    h.state_mut().new_untitled(doc);
    h.state_mut().settings.toolbar.one_column = true;
    common::settle(&mut h);
    let foot = h.get_by_label("Foreground color").rect().top();
    for group in photogon::tools::groups::standard() {
        let tool = group.tools[0];
        let label = format!("{} ({})", tool.full_name(), group.key.name());
        let bottom = h.get_by_label(&label).rect().bottom();
        assert!(bottom < foot, "{label}: {bottom} against {foot}");
    }
    let screen = h.get_by_label("Change Screen Mode (F): Standard Screen Mode");
    assert!(screen.rect().right() <= 46.0 && screen.rect().bottom() < 616.0);
}
