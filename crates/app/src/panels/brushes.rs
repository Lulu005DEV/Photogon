//! The Brushes panel: brush presets in folders, with a picture of each tip.

use crate::widgets::Slider;
use egui::{
    Align2, CollapsingHeader, Color32, FontId, Image, Rect, Sense, TextEdit, Ui, pos2, vec2,
};
use photogon_core::paint::preset::BrushPreset;

use super::brush_preview::{TIP, tip_of};
use super::fill::Fill;
use crate::app::PhotogonApp;
use crate::brushes::Listed;
use crate::dialogs::NameFor;
use crate::files::FileRequest;
use crate::icons::{self, Icon};
use crate::theme;

const ROW: f32 = 34.0;

enum Act {
    Use(Box<BrushPreset>),
    Rename(String),
    Move(String, String),
    NewFolder(String),
    Delete(String),
    Export(Vec<String>),
}

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let fill = Fill::start(ui, "brushes-fill", app.workspace.room);
    search(app, ui);
    size(app, ui);
    let mut act = None;
    egui::ScrollArea::vertical()
        .id_salt("brushes")
        .max_height(fill.list)
        .min_scrolled_height(fill.list)
        .auto_shrink([false, false])
        .show(ui, |ui| folders(app, ui, &mut act));
    footer(app, ui, &mut act);
    fill.finish(ui);
    match act {
        Some(Act::Use(preset)) => {
            app.use_preset(&preset);
            app.status = format!("{} chosen.", preset.name);
        }
        Some(Act::Rename(name)) => app.ask_name(NameFor::RenameBrush(name.clone()), &name),
        Some(Act::NewFolder(name)) => app.ask_name(NameFor::BrushFolder(name), ""),
        Some(Act::Move(name, folder)) => {
            if let Some(note) = app.brushes.move_to(&name, &folder) {
                app.status = note;
            }
        }
        Some(Act::Delete(name)) => delete(app, &name),
        Some(Act::Export(names)) => app.requests.push(FileRequest::ExportBrushes(names)),
        None => {}
    }
}

/// Also used by the panel's menu.
pub fn delete(app: &mut PhotogonApp, name: &str) {
    app.brushes.remove(name);
    app.status = format!("Brush {name} deleted.");
}

fn search(app: &mut PhotogonApp, ui: &mut Ui) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
        icons::paint(ui.painter(), rect, Icon::Search, theme::text_dim());
        let width = ui.available_width() - 8.0;
        let field = TextEdit::singleline(&mut app.brushes.search)
            .hint_text("Search brushes")
            .desired_width(width);
        ui.add(field);
    });
}

fn size(app: &mut PhotogonApp, ui: &mut Ui) {
    let Some(brush) = app.tools.brush_mut() else {
        ui.weak("Choose a painting tool to use a brush.");
        return;
    };
    ui.horizontal(|ui| {
        let label = ui.label("Size");
        ui.spacing_mut().slider_width = (ui.available_width() - 70.0).max(60.0);
        let slider = Slider::new(&mut brush.size, 1.0..=2000.0)
            .logarithmic(true)
            .fixed_decimals(0)
            .suffix(" px");
        ui.add(slider).labelled_by(label.id);
    });
}

fn folders(app: &mut PhotogonApp, ui: &mut Ui, act: &mut Option<Act>) {
    let wanted = app.brushes.search.trim().to_lowercase();
    let all = app.brushes.folders();
    let mine = all.iter().filter(|f| f.1.iter().any(|b| b.own));
    let own: Vec<String> = mine.map(|f| f.0.clone()).collect();
    let mut any = false;
    for (folder, mut brushes) in all {
        brushes.retain(|b| b.preset.name.to_lowercase().contains(&wanted));
        if brushes.is_empty() {
            continue;
        }
        any = true;
        let mut header = CollapsingHeader::new(&folder)
            .id_salt(("brush-folder", &folder))
            .default_open(true);
        if !wanted.is_empty() {
            header = header.open(Some(true));
        }
        let names: Vec<String> = brushes.iter().map(|b| b.preset.name.clone()).collect();
        let shown = header.show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            for b in &brushes {
                let response = row(app, ui, b);
                if response.clicked() {
                    *act = Some(Act::Use(Box::new(b.preset.clone())));
                }
                if b.own {
                    let name = &b.preset.name;
                    response.context_menu(|ui| *act = entries(ui, name, &own).or(act.take()));
                }
            }
        });
        shown.header_response.context_menu(|ui| {
            if ui.button("Export Folder…").clicked() {
                *act = Some(Act::Export(names));
                ui.close();
            }
        });
    }
    if !any {
        ui.weak("No brushes match.");
    }
}

fn entries(ui: &mut Ui, name: &str, folders: &[String]) -> Option<Act> {
    let mut act = None;
    if ui.button("Rename Brush…").clicked() {
        act = Some(Act::Rename(name.to_owned()));
    }
    ui.menu_button("Move to Folder", |ui| {
        for folder in folders {
            if ui.button(folder).clicked() {
                act = Some(Act::Move(name.to_owned(), folder.clone()));
            }
        }
        ui.separator();
        if ui.button("New Folder…").clicked() {
            act = Some(Act::NewFolder(name.to_owned()));
        }
    });
    if ui.button("Export Brush…").clicked() {
        act = Some(Act::Export(vec![name.to_owned()]));
    }
    if ui.button("Delete Brush").clicked() {
        act = Some(Act::Delete(name.to_owned()));
    }
    if act.is_some() {
        ui.close();
    }
    act
}

fn row(app: &mut PhotogonApp, ui: &mut Ui, listed: &Listed) -> egui::Response {
    let preset = &listed.preset;
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, ROW), Sense::click());
    let on = app.brushes.chosen.as_deref() == Some(&preset.name);
    let name = format!("Brush {}", preset.name);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &name));
    if on && std::mem::take(&mut app.brushes.reveal) {
        response.scroll_to_me(Some(egui::Align::Center));
    }
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let texture = tip_of(app, ui.ctx(), listed);
    let fill = match (on, response.hovered()) {
        (true, _) => theme::accent_deep(),
        (false, true) => theme::hover(),
        _ => Color32::TRANSPARENT,
    };
    ui.painter().rect_filled(rect, 3.0, fill);
    let tip = Rect::from_center_size(
        pos2(rect.left() + 18.0, rect.center().y),
        vec2(TIP as f32 / 2.0, TIP as f32 / 2.0),
    );
    ui.painter().rect_filled(tip, 2.0, Color32::from_gray(235));
    Image::new((texture, tip.size())).paint_at(ui, tip);
    ui.painter().with_clip_rect(rect).text(
        pos2(rect.left() + 40.0, rect.center().y),
        Align2::LEFT_CENTER,
        &preset.name,
        FontId::proportional(13.0),
        theme::text(),
    );
    ui.painter().text(
        rect.right_center() - vec2(6.0, 0.0),
        Align2::RIGHT_CENTER,
        format!("{:.0}", preset.settings.size),
        FontId::proportional(11.0),
        theme::text_dim(),
    );
    response
}

fn footer(app: &mut PhotogonApp, ui: &mut Ui, act: &mut Option<Act>) {
    ui.separator();
    let chosen = app.brushes.chosen.clone();
    let mine = chosen.filter(|n| app.brushes.contains(n));
    let can_make = app.tools.brush_mut().is_some();
    ui.horizontal(|ui| {
        ui.add_enabled_ui(can_make, |ui| {
            if icons::button(ui, Icon::Plus, "New Brush…", false, 24.0).clicked() {
                let name = app.brushes.free_name("Brush");
                app.ask_name(NameFor::Brush, &name);
            }
        });
        ui.add_enabled_ui(mine.is_some(), |ui| {
            let tip = "Delete Brush";
            if icons::button(ui, Icon::Trash, tip, false, 24.0).clicked() {
                *act = mine.map(Act::Delete);
            }
        });
    });
}
