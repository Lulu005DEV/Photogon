//! Windows of their own: tabs that were moved out of the main window, and
//! extra windows that show a picture without taking it over. Each is a real
//! operating-system window where the system supports it, and a floating
//! window inside the main one where it does not.
//!
//! None of this has run on a real Windows desktop, on more than one monitor,
//! or at a high-DPI scale (see docs/DETAILS.md).

use egui::{CentralPanel, Context, Frame, Id, ViewportBuilder, ViewportId};

use crate::app::PhotogonApp;
use crate::canvas::{pane, split::viewport_of};
use crate::{commands, theme};

pub fn show_all(app: &mut PhotogonApp, ctx: &Context) {
    let tabs: Vec<u64> = app
        .tabs
        .iter()
        .filter(|t| t.detached)
        .map(|t| t.id)
        .collect();
    for id in tabs {
        tab_window(app, ctx, id);
    }
    let views: Vec<u64> = app.workspace.windows.views.iter().map(|v| v.id).collect();
    for id in views {
        view_window(app, ctx, id);
    }
}

/// A tab in a window of its own, worked in just as in the main window.
fn tab_window(app: &mut PhotogonApp, ctx: &Context, tab_id: u64) {
    let Some(index) = app.tabs.iter().position(|t| t.id == tab_id) else {
        return;
    };
    let title = format!("{} - Photogon", app.tabs[index].name);
    let builder = ViewportBuilder::default()
        .with_title(title)
        .with_inner_size([960.0, 720.0]);
    let (mut close, mut focused) = (false, false);
    let front = app.current;
    ctx.show_viewport_immediate(viewport_of(tab_id), builder, |ui, _class| {
        let ctx = ui.ctx().clone();
        close = ctx.input(|i| i.viewport().close_requested());
        focused = ctx.input(|i| i.viewport().focused == Some(true));
        // The canvas and the shortcuts work on the front tab, so for this
        // window that is the tab it holds.
        app.current = index;
        app.workspace.windows.in_own_window = true;
        commands::handle_shortcuts(app, &ctx);
        CentralPanel::default()
            .frame(Frame::NONE.fill(theme::surround()))
            .show(ui, |ui| crate::canvas::show(app, ui));
        app.workspace.windows.in_own_window = false;
        // Back to the tab that was in front. A shortcut may have closed tabs,
        // so keep it in range.
        app.current = front.min(app.tabs.len().saturating_sub(1));
    });
    if close {
        // Closing the window puts the picture back; it does not close it.
        if let Some(i) = app.tabs.iter().position(|t| t.id == tab_id) {
            app.dock_tab(i);
        }
    } else if focused
        && let Some(i) = app.tabs.iter().position(|t| t.id == tab_id)
        && i != app.current
    {
        app.switch_to(i);
    }
}

/// A window that only looks: zoom and pan are its own, edits come from the
/// main window.
fn view_window(app: &mut PhotogonApp, ctx: &Context, id: u64) {
    let Some(w) = app.workspace.windows.views.iter().position(|v| v.id == id) else {
        return;
    };
    let tab_id = app.workspace.windows.views[w].tab;
    let Some(name) = app
        .tabs
        .iter()
        .find(|t| t.id == tab_id)
        .map(|t| t.name.clone())
    else {
        return;
    };
    let builder = ViewportBuilder::default()
        .with_title(format!("{name} (view) - Photogon"))
        .with_inner_size([720.0, 540.0]);
    let viewport = ViewportId::from_hash_of(("photogon-view", id));
    let mut close = false;
    ctx.show_viewport_immediate(viewport, builder, |ui, _class| {
        close = ui.ctx().input(|i| i.viewport().close_requested());
        CentralPanel::default()
            .frame(Frame::NONE.fill(theme::surround()))
            .show(ui, |ui| {
                let rect = ui.max_rect();
                let (Some(view), Some(tab)) = (
                    app.workspace.windows.views.get_mut(w),
                    app.tabs.iter().find(|t| t.id == tab_id),
                ) else {
                    return;
                };
                let salt = (Id::NULL.with(("view-window", id)), name.as_str());
                pane::show(
                    ui,
                    rect,
                    &mut view.view,
                    &view.cache,
                    &tab.doc,
                    (&app.checker, &app.settings.view),
                    salt,
                );
            });
    });
    if close {
        app.workspace.windows.views.retain(|v| v.id != id);
    }
}
