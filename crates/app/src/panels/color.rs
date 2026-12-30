//! The Color panel: the foreground and background colors.

use egui::{Color32, Ui};
use photogon_core::Rgba8;
use photogon_core::mode::ColorMode;

use super::color_cube;
use super::color_modes::{gray_slider, palette_grid};
use super::color_spaces::{self, Picker};
use super::recent_colors;
use photogon_core::color::{BLACK, WHITE, parse_hex, to_hex};

use crate::app::PhotogonApp;
use crate::color_picker::{solid_box, typed};
use crate::icons::{self, Icon};

pub fn to_color32(c: Rgba8) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let mode = app.tab().map(|t| t.doc.info.mode.clone());
    if let Some(mode) = mode.filter(|m| m.is_single_channel() || matches!(m, ColorMode::Indexed(_)))
    {
        mode_colours(app, ui, &mode);
        return;
    }
    // In a low panel only the cube shows; the numbers need room.
    let numbers = app.workspace.room > 230.0 || app.tools.options.picker != Picker::Square;
    if app.tools.options.picker != Picker::Square {
        header(app, ui);
    }
    ui.spacing_mut().slider_width = ui.available_width().min(180.0);
    match app.tools.options.picker {
        Picker::Square => {
            let rows = if app.workspace.room > 150.0 { 2 } else { 0 };
            let recent = recent_colors::height(rows);
            let rest = if numbers { 74.0 } else { 14.0 } + recent;
            let height = (app.workspace.room - rest).clamp(70.0, 256.0);
            color_cube::show(app, ui, height);
            let picked = recent_colors::rows(ui, &app.settings.recent_colors, rows);
            app.foreground = picked.unwrap_or(app.foreground);
        }
        Picker::Hsb => color_spaces::hsb(ui, &mut app.foreground),
        Picker::Lab => color_spaces::lab(ui, &mut app.foreground),
        Picker::Cmyk => {
            let press = typed::press_of(app.tab().map(|t| &t.doc));
            color_spaces::cmyk(ui, press.as_deref(), &mut app.foreground);
        }
    }
    if !numbers {
        return;
    }
    color_spaces::readout(app, ui);
    ui.horizontal(|ui| {
        let label = ui.label("Hex");
        let id = ui.make_persistent_id("hex");
        let current = to_hex(app.foreground);
        let mut text = ui
            .data(|d| d.get_temp::<String>(id))
            .unwrap_or_else(|| current.clone());
        let edit = ui
            .add(egui::TextEdit::singleline(&mut text).desired_width(80.0))
            .labelled_by(label.id);
        if edit.has_focus() {
            ui.data_mut(|d| d.insert_temp(id, text.clone()));
        } else {
            if edit.lost_focus()
                && let Some(parsed) = parse_hex(&text)
            {
                app.foreground = parsed;
            }
            ui.data_mut(|d| d.remove_temp::<String>(id));
        }
    });
}

/// The two colours, a button that swaps them, and the kind of picker.
fn header(app: &mut PhotogonApp, ui: &mut Ui) {
    ui.horizontal_wrapped(|ui| {
        for (name, color) in [
            ("Foreground Color", &mut app.foreground),
            ("Background Color", &mut app.background),
        ] {
            solid_box(ui, name, color).on_hover_text(name);
        }
        if icons::button(ui, Icon::Swap, "Swap colors (X)", false, 22.0).clicked() {
            std::mem::swap(&mut app.foreground, &mut app.background);
        }
        let picker = &mut app.tools.options.picker;
        let shown = Picker::ALL.iter().find(|p| p.0 == *picker);
        egui::ComboBox::from_id_salt("color-picker-kind")
            .selected_text(shown.map_or("", |p| p.1))
            .show_ui(ui, |ui| {
                for (kind, name) in Picker::ALL {
                    ui.selectable_value(picker, kind, name);
                }
            })
            .response
            .on_hover_text("Picker");
    });
}

/// Foreground and background for a mode with one channel or a colour table.
fn mode_colours(app: &mut PhotogonApp, ui: &mut Ui, mode: &ColorMode) {
    ui.weak(format!("{} mode", mode.short()));
    for (name, fg) in [("Foreground", true), ("Background", false)] {
        let color = if fg {
            &mut app.foreground
        } else {
            &mut app.background
        };
        ui.horizontal(|ui| {
            ui.label(name);
            let swatch = to_color32(*color);
            let (rect, _) = ui.allocate_exact_size(egui::vec2(28.0, 18.0), egui::Sense::hover());
            ui.painter().rect_filled(rect, 2.0, swatch);
        });
        match mode {
            ColorMode::Indexed(palette) => palette_grid(ui, palette, color),
            other => gray_slider(ui, color, *other == ColorMode::Bitmap),
        }
    }
    if ui.small_button("Reset").on_hover_text("D").clicked() {
        app.foreground = BLACK;
        app.background = WHITE;
    }
}
