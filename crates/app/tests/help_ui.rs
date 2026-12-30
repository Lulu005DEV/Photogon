//! The Help menu, the shortcut list, About, and the Type menu's panels.

#![allow(clippy::unwrap_used)]

mod common;

use common::{frames, with_document};
use egui_kittest::kittest::Queryable;
use photogon::dialogs::Dialog;
use photogon::workspace::layout::PanelId;

fn open_menu(h: &mut common::App, name: &str) {
    h.get_by_label(name).click();
    frames(h);
}

#[test]
fn the_help_menu_offers_search_the_shortcut_list_and_about() {
    let mut h = with_document(40, 30);
    open_menu(&mut h, "Help");
    assert!(h.query_by_label_contains("Search Commands…").is_some());
    assert!(h.query_by_label_contains("Keyboard Shortcuts…").is_some());
    assert!(h.query_by_label_contains("About Photogon").is_some());
}

#[test]
fn the_shortcut_list_shows_tools_and_commands_and_filters() {
    let mut h = with_document(40, 30);
    open_menu(&mut h, "Help");
    h.get_by_label_contains("Keyboard Shortcuts…").click();
    frames(&mut h);
    assert!(matches!(h.state().dialog, Some(Dialog::ShortcutList(_))));
    assert!(h.query_by_label("Rectangular Marquee").is_some(), "a tool");
    assert!(
        h.query_by_label("Save As…").is_some(),
        "a command with keys"
    );
    assert!(
        h.query_by_label("Place…").is_none(),
        "a command with no keys is left out"
    );
    h.get_by_role_and_label(egui::Role::TextInput, "Filter")
        .click();
    h.step();
    h.get_by_role_and_label(egui::Role::TextInput, "Filter")
        .type_text("marquee");
    frames(&mut h);
    assert!(h.query_by_label("Elliptical Marquee").is_some());
    assert!(
        h.query_by_label("Save As…").is_none(),
        "the filter narrows the list"
    );
    h.get_by_label("Close").click();
    frames(&mut h);
    assert!(h.state().dialog.is_none());
}

#[test]
fn the_licenses_are_one_button_away_in_about() {
    let mut h = with_document(40, 30);
    open_menu(&mut h, "Help");
    h.get_by_label_contains("About Photogon").click();
    frames(&mut h);
    assert!(h.query_by_label_contains("NO WARRANTY").is_some());
    h.get_by_label("Licenses…").click();
    frames(&mut h);
    h.get_by_label_contains("GNU GENERAL PUBLIC LICENSE");
    h.get_by_label("Libraries").click();
    frames(&mut h);
    h.get_by_label_contains("What is in Photogon besides Photogon");
    h.get_by_label("Back").click();
    frames(&mut h);
    h.get_by_label("OK").click();
    frames(&mut h);
    assert!(h.state().dialog.is_none());
}

#[test]
fn every_library_is_in_the_list_of_licenses() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../");
    let read = |name: &str| std::fs::read_to_string(format!("{root}{name}")).unwrap();
    let (cargo, list) = (read("Cargo.toml"), read("THIRD-PARTY.txt"));
    let part = cargo.split("[workspace.dependencies]").nth(1).unwrap();
    let names = part
        .lines()
        .take_while(|l| !l.starts_with('['))
        .filter_map(|l| l.split_once(" = "))
        .map(|(name, _)| name)
        .filter(|n| !n.starts_with('#') && !n.starts_with("photogon"));
    // Used for building or testing only.
    let apart = ["winresource", "egui_kittest"];
    let names: Vec<&str> = names.filter(|n| !apart.contains(n)).collect();
    assert!(names.len() > 30, "{names:?}");
    for name in names {
        let entry = format!("  {name} ");
        assert!(list.contains(&entry), "{name}: run scripts/licenses.py");
    }
}

#[test]
fn about_names_photogon_the_version_and_the_limits() {
    let mut h = with_document(40, 30);
    open_menu(&mut h, "Help");
    h.get_by_label_contains("About Photogon").click();
    frames(&mut h);
    let text = format!("Photogon {}", env!("CARGO_PKG_VERSION"));
    assert!(h.query_by_label(&text).is_some(), "the version is shown");
    assert!(
        h.query_by_label_contains("not made by or connected to")
            .is_some()
    );
    assert!(
        h.query_by_label_contains("UNTESTED").is_some(),
        "it says what has not run on real Windows"
    );
    let all = format!("{:?}", h.root());
    assert!(
        !all.to_lowercase().contains("lamina"),
        "no old name anywhere in the window"
    );
}

#[test]
fn the_type_menu_switches_the_text_panels() {
    let mut h = with_document(40, 30);
    h.state_mut().settings.layout.hide(PanelId::Character);
    frames(&mut h);
    open_menu(&mut h, "Type");
    h.get_by_label("Panels").click();
    frames(&mut h);
    assert!(
        h.query_by_label("Paragraph").is_some(),
        "its neighbors are listed too"
    );
    h.get_by_label("Character").click();
    frames(&mut h);
    assert!(h.state().settings.layout.is_shown(PanelId::Character));
}
