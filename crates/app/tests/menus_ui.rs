//! Customising the menus and giving tools extra keys.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, frames, run_command, with_document};
use egui::Key;
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::dialogs::Dialog;
use photogon::settings::Settings;
use photogon::tools::Tool;

fn open_menu(h: &mut App, name: &str) {
    h.get_by_label(name).click();
    frames(h);
}

#[test]
fn a_hidden_command_leaves_its_menu_but_still_runs() {
    let mut h = with_document(40, 30);
    open_menu(&mut h, "File");
    assert!(h.query_by_label_contains("Save As…").is_some());
    h.key_press(Key::Escape);
    frames(&mut h);
    run_command(&mut h, Command::CustomizeMenus);
    frames(&mut h);
    h.get_by_role_and_label(egui::Role::TextInput, "Filter")
        .click();
    h.step();
    h.get_by_role_and_label(egui::Role::TextInput, "Filter")
        .type_text("save as");
    frames(&mut h);
    h.get_by_label("Save As…").click();
    frames(&mut h);
    h.get_by_label("Done").click();
    frames(&mut h);
    assert!(h.state().settings.menus.is_hidden(Command::SaveAs));
    open_menu(&mut h, "File");
    assert!(
        h.query_by_label_contains("Save As…").is_none(),
        "gone from the menu"
    );
    assert!(
        h.query_by_label_contains("Open…").is_some(),
        "the rest of the menu is still there"
    );
    assert!(
        Command::SaveAs.enabled(h.state()),
        "the command itself is still there"
    );
}

#[test]
fn cancel_puts_the_menus_back_and_protected_commands_are_not_offered() {
    let mut h = with_document(40, 30);
    run_command(&mut h, Command::CustomizeMenus);
    frames(&mut h);
    assert!(
        h.query_by_label("Preferences…").is_none(),
        "Preferences cannot be hidden"
    );
    assert!(h.query_by_label("Exit").is_some() || h.query_by_label("Save").is_some());
    h.get_by_label("Open…").click();
    frames(&mut h);
    assert!(h.state().settings.menus.is_hidden(Command::Open));
    h.get_by_label("Cancel").click();
    frames(&mut h);
    assert!(!h.state().settings.menus.is_hidden(Command::Open));
    assert!(h.state().dialog.is_none());
}

#[test]
fn an_extra_key_chooses_its_tool_and_can_be_removed() {
    let mut h = with_document(40, 30);
    choose(&mut h, Tool::Brush);
    run_command(&mut h, Command::ToolKeys);
    frames(&mut h);
    assert!(matches!(h.state().dialog, Some(Dialog::ToolKeys(_))));
    h.get_by_label("Assign").click();
    frames(&mut h);
    assert_eq!(
        h.state()
            .settings
            .tool_keys
            .get("Lasso")
            .map(String::as_str),
        Some("N")
    );
    h.get_by_label("Done").click();
    frames(&mut h);
    h.key_press(Key::N);
    frames(&mut h);
    assert_eq!(h.state().tools.current, Tool::Lasso);
    // The old letter still starts its group.
    h.key_press(Key::B);
    frames(&mut h);
    assert_eq!(h.state().tools.current, Tool::Brush);
    run_command(&mut h, Command::ToolKeys);
    frames(&mut h);
    h.get_by_label("Remove key for Lasso").click();
    frames(&mut h);
    assert!(h.state().settings.tool_keys.is_empty());
}

#[test]
fn menu_and_key_choices_survive_the_settings_file() {
    let mut s = Settings::default();
    s.menus.set_hidden(Command::Open, true);
    s.tool_keys.insert("Lasso".into(), "K".into());
    let back: Settings = serde_json::from_str(&s.to_json()).unwrap();
    assert!(back.menus.is_hidden(Command::Open));
    assert_eq!(back.tool_keys["Lasso"], "K");
}

/// The least a window can be, which is also about what a 1080p screen at 150%
/// has left. A menu that ran past its foot would keep its last entries away.
#[test]
fn every_menu_stays_inside_a_low_window() {
    use egui::{AreaState, Order, vec2};
    let mut h = with_document(40, 30);
    h.set_size(vec2(1100.0, 600.0));
    frames(&mut h);
    let names = [
        "File", "Edit", "Image", "Layer", "Type", "Select", "Filter", "View", "Window", "Help",
    ];
    for name in names {
        // Some of the names stand in the options bar as well.
        let title = |h: &App| {
            let mut all = h.get_all_by_label(name);
            all.find(|n| n.rect().top() < 20.0).unwrap().click();
        };
        title(&h);
        frames(&mut h);
        let ctx = h.ctx.clone();
        let all: Vec<_> = ctx.memory(|m| m.layer_ids().collect());
        let open = all.iter().filter(|l| l.order == Order::Foreground);
        let areas = open.filter_map(|l| Some(AreaState::load(&ctx, l.id)?.rect()));
        let menu = areas.max_by(|a, b| a.area().total_cmp(&b.area())).unwrap();
        assert!(
            menu.top() > 10.0 && menu.bottom() <= 600.0,
            "{name}: {menu}"
        );
        h.key_press(Key::Escape);
        frames(&mut h);
    }
}
