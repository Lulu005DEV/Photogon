//! The menus at the panels' top right, the Window menu and its keys, and the
//! two buttons at the right end of the options bar.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, click, frames, only_panel, panel_menu, run_command, ticked, with_document};
use egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::dialogs::{Dialog, PrefsPage};
use photogon::panels::color_spaces::Picker;
use photogon::settings::panels::{Readout, ThumbSize};
use photogon::workspace::layout::PanelId as P;

fn names(h: &App) -> Vec<String> {
    let doc = &h.state().tab().unwrap().doc;
    let rows = doc.all_rows();
    let name = |r: &photogon_core::doc::Row| doc.layer(r.id).unwrap().props.name.clone();
    rows.iter().map(name).collect()
}

#[test]
fn every_panel_menu_ends_with_close_and_close_tab_group() {
    let mut h = with_document(100, 80);
    for &id in P::ALL {
        only_panel(&mut h, id);
        click(&mut h, &format!("{} menu", id.tab()));
        assert!(h.query_by_label("Close Tab Group").is_some(), "{id:?}");
        for gone in ["Dock Left", "Dock Right", "Move Up", "Move Down", "Float"] {
            assert!(h.query_by_label(gone).is_none(), "{id:?} still has {gone}");
        }
        click(&mut h, "Close");
        assert!(!h.state().settings.layout.is_shown(id), "{id:?} closed");
    }
}

#[test]
fn the_layers_menu_makes_groups_and_clipping_masks() {
    let mut h = with_document(100, 80);
    only_panel(&mut h, P::Layers);
    panel_menu(&mut h, P::Layers, "New Group");
    assert_eq!(names(&h), ["Group 1", "Background"]);
    run_command(&mut h, Command::Undo);
    run_command(&mut h, Command::NewLayer);
    run_command(&mut h, Command::NewLayer);
    let doc = &h.state().tab().unwrap().doc;
    let top: Vec<_> = doc.all_rows().iter().take(2).map(|r| r.id).collect();
    h.state_mut().tab_mut().unwrap().chosen = top;
    frames(&mut h);
    panel_menu(&mut h, P::Layers, "New Group from Layers…");
    click(&mut h, "OK");
    assert_eq!(names(&h), ["Group 1", "Layer 2", "Layer 1", "Background"]);
    run_command(&mut h, Command::Undo);
    let layer = |h: &App| h.state().tab().unwrap().doc.active_layer().unwrap().clone();
    panel_menu(&mut h, P::Layers, "Create Clipping Mask Ctrl+Alt+G");
    assert!(layer(&h).props.clipped);
    panel_menu(&mut h, P::Layers, "Release Clipping Mask Ctrl+Alt+G");
    assert!(!layer(&h).props.clipped);
    panel_menu(&mut h, P::Layers, "Lock Layers Ctrl+/");
    assert!(layer(&h).props.locks.all());
}

#[test]
fn layers_panel_options_change_the_thumbnails() {
    let mut h = with_document(100, 80);
    only_panel(&mut h, P::Layers);
    run_command(&mut h, Command::NewLayer);
    let size = |h: &App| h.get_by_label("Edit pixels of Layer 1").rect().size();
    let medium = size(&h);
    panel_menu(&mut h, P::Layers, "Panel Options…");
    click(&mut h, "Large");
    click(&mut h, "Layer Bounds");
    click(&mut h, "OK");
    let prefs = &h.state().settings.panels;
    assert_eq!(
        (prefs.thumbs, prefs.thumbs_layer_bounds),
        (ThumbSize::Large, true)
    );
    assert!(size(&h).x > medium.x * 1.7);
    panel_menu(&mut h, P::Layers, "Panel Options…");
    click(&mut h, "None");
    click(&mut h, "Cancel");
    assert_eq!(h.state().settings.panels.thumbs, ThumbSize::Large);
    panel_menu(&mut h, P::Layers, "Panel Options…");
    click(&mut h, "None");
    click(&mut h, "OK");
    assert!(h.query_by_label("Edit pixels of Layer 1").is_none());
}

#[test]
fn color_info_histogram_and_history_menus_change_their_panels() {
    let mut h = with_document(100, 80);
    only_panel(&mut h, P::Colour);
    click(&mut h, "Color menu");
    assert!(ticked(&h, "Hue Cube"));
    click(&mut h, "HSB sliders");
    assert_eq!(h.state().tools.options.picker, Picker::Hsb);

    only_panel(&mut h, P::Info);
    panel_menu(&mut h, P::Info, "Panel Options…");
    h.get_by_role_and_label(egui::Role::ComboBox, "Second Color Readout")
        .click();
    frames(&mut h);
    click(&mut h, "HSB Color");
    click(&mut h, "OK");
    let ways = h.state().settings.panels.info;
    assert_eq!(ways, [Readout::Actual, Readout::Hsb]);
    let at = common::screen(&h, 20.0, 20.0);
    h.hover_at(at);
    common::settle(&mut h);
    frames(&mut h);
    assert!(h.query_by_label_contains("S 0  B 100").is_some());

    only_panel(&mut h, P::Histogram);
    common::settle(&mut h);
    for _ in 0..100 {
        if h.query_by_label("Mean").is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        h.step();
    }
    assert!(h.query_by_label("Mean").is_some());
    panel_menu(&mut h, P::Histogram, "Compact View");
    assert!(h.query_by_label("Mean").is_none());

    only_panel(&mut h, P::History);
    panel_menu(&mut h, P::History, "New Snapshot");
    assert_eq!(h.state().tab().unwrap().snapshots.len(), 1);
    panel_menu(&mut h, P::History, "History Options…");
    let Some(Dialog::Preferences(p)) = &h.state().dialog else {
        panic!("Preferences did not open");
    };
    assert_eq!(p.page, PrefsPage::Performance);
}

#[test]
fn paths_comps_and_actions_have_their_commands() {
    let mut h = with_document(100, 80);
    only_panel(&mut h, P::Paths);
    panel_menu(&mut h, P::Paths, "New Path");
    panel_menu(&mut h, P::Paths, "Duplicate Path");
    assert_eq!(common::paths(&h).len(), 2);
    panel_menu(&mut h, P::Paths, "Delete Path");
    assert_eq!(common::paths(&h).len(), 1);

    only_panel(&mut h, P::LayerComps);
    panel_menu(&mut h, P::LayerComps, "New Layer Comp…");
    click(&mut h, "OK");
    let comps = |h: &App| h.state().tab().unwrap().doc.extras.comps.clone();
    assert_eq!(comps(&h)[0].name, "Layer Comp 1");
    panel_menu(&mut h, P::LayerComps, "Delete Layer Comp");
    assert!(comps(&h).is_empty());

    only_panel(&mut h, P::Actions);
    panel_menu(&mut h, P::Actions, "Start Recording");
    assert!(h.state().workspace.automation.recording.is_some());
    panel_menu(&mut h, P::Actions, "Stop Recording");
    assert!(h.state().workspace.automation.recording.is_none());
}

#[test]
fn the_window_menu_ticks_what_is_on_screen_and_starts_with_workspace() {
    let mut h = with_document(100, 80);
    click(&mut h, "Window");
    let first = h.get_by_label("Workspace").rect().top();
    for later in ["Arrange", "Edit Toolbar…", "Hide Panels Tab", "Layers"] {
        assert!(h.get_by_label(later).rect().top() > first, "{later}");
    }
    assert!(ticked(&h, "Layers") && ticked(&h, "Color") && ticked(&h, "Properties"));
    assert!(!ticked(&h, "Channels"), "a tab behind another");
    assert!(!ticked(&h, "History"), "an icon");
    click(&mut h, "Channels");
    assert!(h.state().settings.layout.is_front(P::Channels));
    click(&mut h, "Window");
    assert!(ticked(&h, "Channels") && !ticked(&h, "Layers"));
    click(&mut h, "History");
    assert_eq!(h.state().workspace.flyout, Some(P::History));
    click(&mut h, "Window");
    click(&mut h, "Navigator");
    assert!(h.state().settings.layout.is_shown(P::Navigator));
    assert_eq!(
        h.state().workspace.flyout,
        Some(P::Navigator),
        "by Info's icon"
    );
}

#[test]
fn the_panel_keys_open_and_close_their_panels() {
    let mut h = with_document(100, 80);
    let press = |h: &mut App, mods, key| {
        h.key_press_modifiers(mods, key);
        frames(h);
    };
    let shown = |h: &App, id| h.state().settings.layout.is_shown(id);
    press(&mut h, Modifiers::NONE, Key::F7);
    assert!(!shown(&h, P::Layers) && shown(&h, P::Channels));
    press(&mut h, Modifiers::NONE, Key::F7);
    assert!(h.state().settings.layout.is_front(P::Layers));
    press(&mut h, Modifiers::NONE, Key::F6);
    assert!(!shown(&h, P::Colour));
    // With every panel hidden, a key brings them back instead of closing.
    press(&mut h, Modifiers::NONE, Key::Tab);
    assert!(!h.state().panel_visible(P::Layers));
    press(&mut h, Modifiers::NONE, Key::F7);
    assert!(h.state().panel_visible(P::Layers));
    for (mods, key, id) in [
        (Modifiers::NONE, Key::F5, P::BrushSettings),
        (Modifiers::NONE, Key::F8, P::Info),
        (Modifiers::ALT, Key::F9, P::Actions),
    ] {
        press(&mut h, mods, key);
        assert_eq!(h.state().workspace.flyout, Some(id));
        press(&mut h, mods, key);
        assert_eq!(h.state().workspace.flyout, None, "the same key closes it");
        assert!(shown(&h, id), "its icon stays");
    }
}

#[test]
fn the_options_bar_ends_with_search_and_the_workspaces() {
    let mut h = with_document(100, 80);
    click(&mut h, "Choose a Workspace");
    assert!(ticked(&h, "Essentials"));
    click(&mut h, "Painting");
    assert_eq!(h.state().settings.workspaces.current, "Painting");
    assert!(h.state().settings.layout.is_front(P::Brushes));
    click(&mut h, "Search (Ctrl+F)");
    assert!(matches!(h.state().dialog, Some(Dialog::Palette(_))));
}
