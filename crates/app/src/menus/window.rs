//! The Window menu: panels, workspaces and the screen.

use egui::{Button, Ui};

use super::{gutter, item, items, ticked, toggle};
use crate::app::PhotogonApp;
use crate::commands::Command;
use crate::dialogs::{Dialog, SaveWorkspace};
use crate::workspace::layout::PanelId;
use crate::workspace::presets::Workspaces;

const TASK_NOTE: &str = "A bar below the picture with what is of use next. A right click beside the picture hides and shows it, too.";

pub fn window_menu(app: &mut PhotogonApp, ui: &mut Ui) {
    gutter(ui);
    ui.menu_button("Workspace", |ui| workspaces(app, ui));
    ui.menu_button("Arrange", |ui| arrange(app, ui));
    ui.separator();
    items(
        app,
        ui,
        &[
            Command::EditToolbar,
            Command::ToolKeys,
            Command::CustomizeMenus,
        ],
    );
    ui.separator();
    let bar = app.settings.look.task_bar;
    toggle(app, ui, Command::ContextTaskBar, bar, TASK_NOTE);
    ui.separator();
    item(app, ui, Command::HidePanels);
    item(app, ui, Command::HideSidePanels);
    ui.separator();
    panel_switches(app, ui, PanelId::ALL);
    documents(app, ui);
}

/// The open pictures, the one in front ticked.
fn documents(app: &mut PhotogonApp, ui: &mut Ui) {
    if app.tabs.is_empty() {
        return;
    }
    ui.separator();
    let mut go = None;
    for (i, tab) in app.tabs.iter().enumerate() {
        ui.push_id(tab.id, |ui| {
            let on = i == app.current;
            let name = format!("{} {}", i + 1, tab.name);
            if ticked(ui, true, on, &name, Button::new(&name)).clicked() {
                go = Some(i);
            }
        });
    }
    if let Some(i) = go {
        app.switch_to(i);
        ui.close();
    }
}

/// The command that opens and closes a panel, for the ones that have one.
fn command_for(id: PanelId) -> Option<Command> {
    Command::ALL
        .iter()
        .copied()
        .find(|c| crate::commands::panel_of(*c) == Some(id))
}

/// Panels that can be shown or hidden, ticked while they are on screen.
pub fn panel_switches(app: &mut PhotogonApp, ui: &mut Ui, panels: &[PanelId]) {
    for &id in panels {
        let on = app.panel_visible(id);
        let mut button = Button::new(id.title());
        if let Some(command) = command_for(id) {
            button = super::with_shortcut(app, ui, button, command);
        }
        if ticked(ui, true, on, id.title(), button).clicked() {
            app.toggle_panel(id);
            ui.close();
        }
    }
}

/// The workspaces; also what the button in the options bar opens.
pub fn workspaces(app: &mut PhotogonApp, ui: &mut Ui) {
    gutter(ui);
    let current = app.settings.workspaces.current.clone();
    for name in app.settings.workspaces.names() {
        if ticked(ui, true, name == current, &name, Button::new(&name)).clicked() {
            app.use_workspace(&name);
            ui.close();
        }
    }
    ui.separator();
    if ui.button("New Workspace…").clicked() {
        let name = String::new();
        app.dialog = Some(Dialog::SaveWorkspace(SaveWorkspace { name }));
        ui.close();
    }
    let changed = app.workspace_changed();
    let reset = Button::new(format!("Reset {current}"));
    if ui.add_enabled(changed, reset).clicked() {
        app.reset_workspace();
        ui.close();
    }
    let own = !Workspaces::is_built_in(&current);
    let delete = Button::new(format!("Delete {current}"));
    if ui
        .add_enabled(own, delete)
        .on_disabled_hover_text("The workspaces that come with Photogon stay.")
        .clicked()
    {
        app.delete_workspace(&current);
        ui.close();
    }
}

const TILE_NOTE: &str =
    "Basic: the other picture can be zoomed and panned. Click it to work in it.";

fn arrange(app: &mut PhotogonApp, ui: &mut Ui) {
    use Command as C;
    for command in [C::TileSideBySide, C::TileStacked] {
        super::toggle(app, ui, command, false, TILE_NOTE);
    }
    super::toggle(
        app,
        ui,
        C::SecondView,
        false,
        "Basic: a second pane with a zoom of its own. Edits show in both.",
    );
    super::toggle(
        app,
        ui,
        C::NewViewWindow,
        false,
        "Basic: a window that follows this picture. It can be zoomed and panned, not edited.",
    );
    items(app, ui, &[C::SinglePane]);
    ui.separator();
    items(app, ui, &[C::TabToWindow, C::TabToMain]);
    ui.separator();
    items(app, ui, &[C::NextDocument, C::PreviousDocument]);
}
