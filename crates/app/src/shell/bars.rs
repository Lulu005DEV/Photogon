//! The options bar: the tool's settings, then the workspace switcher and the
//! search button at the right end.

use egui::{Align, Layout, Popup, Rect, ScrollArea, Sense, Ui, UiBuilder, vec2};

use crate::app::PhotogonApp;
use crate::commands::Command;
use crate::icons::{self, Icon};
use crate::theme;
use crate::tools;

/// The room the two buttons at the right end take.
const RIGHT: f32 = 66.0;
/// What Apply and Cancel take beside them while transforming or typing.
const FINISH: f32 = 66.0;

pub fn options(app: &mut PhotogonApp, ui: &mut Ui) {
    let whole = ui.max_rect();
    let typing = app.transform.is_none() && app.tools.text.is_some();
    let finish = if typing || app.transform.is_some() {
        FINISH
    } else {
        0.0
    };
    let split = whole.right() - RIGHT - finish;
    let left = Rect::from_min_max(whole.min, egui::pos2(split, whole.bottom()));
    let right = Rect::from_min_max(egui::pos2(split, whole.top()), whole.max);
    ui.scope_builder(UiBuilder::new().max_rect(left), |ui| {
        ui.shrink_clip_rect(left);
        if !crate::canvas::compare::bar(app, ui) {
            settings(app, ui);
        }
    });
    let layout = Layout::right_to_left(Align::Center);
    ui.scope_builder(UiBuilder::new().max_rect(right).layout(layout), |ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        switcher(app, ui);
        let find = Command::CommandSearch;
        ui.add_enabled_ui(find.enabled(app), |ui| {
            if icons::button(ui, Icon::Search, "Search (Ctrl+F)", false, 26.0).clicked() {
                let ctx = ui.ctx().clone();
                app.run(&ctx, find);
            }
        });
        ui.separator();
        if app.transform.is_some() {
            crate::transforming::finish_buttons(app, ui);
            ui.separator();
        } else if typing {
            tools::type_bar::finish_buttons(app, ui);
            ui.separator();
        }
    });
}

fn settings(app: &mut PhotogonApp, ui: &mut Ui) {
    if app.transform.is_some() {
        // The transform bar is wider than a small window, so it scrolls.
        ScrollArea::horizontal()
            .id_salt("transform-bar")
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| crate::transforming::bar(app, ui));
            });
        return;
    }
    // Some tools have more options than a small window is wide, so the bar scrolls.
    ScrollArea::horizontal()
        .id_salt("options-bar")
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                tools::preset_bar::menu(app, ui);
                ui.separator();
                tools::bar::show(app, ui);
            });
        });
}

/// A small window with panels at its side; opens the list of workspaces.
fn switcher(app: &mut PhotogonApp, ui: &mut Ui) {
    let (rect, response) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, enabled, "Choose a Workspace")
    });
    let open = Popup::is_id_open(ui.ctx(), Popup::default_response_id(&response));
    if open || response.hovered() {
        ui.painter().rect_filled(rect, 5.0, theme::hover());
    }
    icons::paint(
        ui.painter(),
        rect.shrink(4.5),
        Icon::Workspace,
        theme::text(),
    );
    Popup::menu(&response).show(|ui| {
        ui.set_min_width(180.0);
        crate::menus::window::workspaces(app, ui);
    });
    let current = &app.settings.workspaces.current;
    response.on_hover_text(format!("Workspace: {current}"));
}
