//! Command search finding tools, panels and workspaces.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, frames, with_document};
use egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::tools::Tool;
use photogon::workspace::layout::PanelId;

fn search(h: &mut App, text: &str) {
    h.key_press_modifiers(Modifiers::COMMAND, Key::F);
    frames(h);
    h.get_all_by_role(egui::Role::TextInput)
        .last()
        .unwrap()
        .type_text(text);
    frames(h);
}

#[test]
fn a_tool_can_be_found_and_chosen_by_name() {
    let mut h = with_document(40, 30);
    h.state_mut().tools.select(Tool::Brush);
    search(&mut h, "tool lasso");
    assert!(h.query_by_label("Tool: Lasso").is_some());
    h.get_by_label("Tool: Lasso").click();
    frames(&mut h);
    assert_eq!(h.state().tools.current, Tool::Lasso);
    assert!(h.state().dialog.is_none());
}

#[test]
fn a_panel_can_be_found_and_it_comes_back_from_hiding() {
    let mut h = with_document(40, 30);
    assert!(!h.state().settings.layout.is_shown(PanelId::Navigator));
    common::run_command(&mut h, Command::HidePanels);
    assert!(!h.state().workspace.screen.panels());
    search(&mut h, "panel navigator");
    h.get_by_label("Panel: Navigator").click();
    frames(&mut h);
    assert!(h.state().settings.layout.is_shown(PanelId::Navigator));
    assert!(
        h.state().workspace.screen.panels(),
        "hidden panels are brought back"
    );
    assert!(h.query_all_by_label("Navigator panel").count() > 0);
}

#[test]
fn a_workspace_can_be_found_and_switched_to() {
    let mut h = with_document(40, 30);
    search(&mut h, "workspace painting");
    h.get_by_label("Workspace: Painting").click();
    frames(&mut h);
    assert_eq!(h.state().settings.workspaces.current, "Painting");
}
