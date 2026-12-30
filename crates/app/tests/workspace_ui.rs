//! The Navigator, Info and Histogram panels, the Window menu and workspaces.

#![allow(clippy::unwrap_used)]

mod common;

use common::with_document;
use egui_kittest::kittest::Queryable;
use photogon::workspace::layout::PanelId;

#[test]
fn switching_workspaces_moves_the_panels_and_saving_keeps_your_own() {
    let mut h = with_document(100, 100);
    let app = h.state_mut();
    assert!(app.use_workspace("Photography"));
    assert!(app.settings.layout.is_shown(PanelId::Histogram));
    assert_eq!(app.settings.workspaces.current, "Photography");
    assert!(!app.use_workspace("No such workspace"));
    app.settings.layout.hide(PanelId::Layers);
    assert!(app.workspace_changed());
    assert!(app.save_workspace("Mine"));
    assert!(!app.save_workspace("Painting"), "built-in names are taken");
    assert!(app.use_workspace("Essentials"));
    assert!(app.settings.layout.is_shown(PanelId::Layers));
    assert!(app.use_workspace("Mine"));
    assert!(!app.settings.layout.is_shown(PanelId::Layers));
    app.reset_workspace();
    assert!(!app.workspace_changed());
    app.delete_workspace("Mine");
    assert_eq!(app.settings.workspaces.current, "Essentials");
    assert!(app.settings.layout.is_shown(PanelId::Layers));
}

#[test]
fn the_window_menu_lists_and_applies_workspaces() {
    let mut h = with_document(100, 100);
    h.get_by_label("Window").click();
    common::frames(&mut h);
    h.get_by_label("Workspace").click();
    common::frames(&mut h);
    h.get_by_label("Painting").click();
    common::frames(&mut h);
    assert_eq!(h.state().settings.workspaces.current, "Painting");
    assert!(h.state().settings.layout.is_shown(PanelId::BrushSettings));
}

#[test]
fn new_workspace_asks_for_a_name_and_refuses_a_built_in_one() {
    let mut h = with_document(100, 100);
    h.get_by_label("Window").click();
    common::frames(&mut h);
    h.get_by_label("Workspace").click();
    common::frames(&mut h);
    h.get_by_label("New Workspace…").click();
    common::frames(&mut h);
    h.get_by_label("Name").type_text("Painting");
    common::frames(&mut h);
    assert!(
        h.query_by_label_contains("belongs to a workspace")
            .is_some()
    );
    h.get_by_label("Save").click();
    common::frames(&mut h);
    assert!(h.state().settings.workspaces.saved.is_empty());
    h.get_by_label("Cancel").click();
    common::frames(&mut h);
    assert!(h.query_by_label("New Workspace").is_none());
}
