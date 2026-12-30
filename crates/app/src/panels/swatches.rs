//! The Swatches panel: click for the foreground colour, Alt-click for the
//! background, right-click to remove one.

use egui::{Button, Sense, Stroke, StrokeKind, TextEdit, Ui, WidgetInfo, vec2};

use super::color::to_color32;
use super::recent_colors;
use crate::app::PhotogonApp;
use crate::color_picker;

const CELL: f32 = 22.0;

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let mut pick = None;
    let mut remove = None;
    let mut recolored = None;
    if let Some(c) = recent_colors::rows(ui, &app.settings.recent_colors, 1) {
        pick = Some((c, alt_held(ui)));
    }
    ui.add_space(4.0);
    ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
    ui.horizontal_wrapped(|ui| {
        for (i, swatch) in app.swatches.list.iter().enumerate() {
            let (rect, response) = ui.allocate_exact_size(vec2(CELL, CELL), Sense::click());
            ui.painter()
                .rect_filled(rect, 2.0, to_color32(swatch.color));
            let edge = if swatch.color == app.foreground {
                Stroke::new(2.0, crate::theme::accent())
            } else {
                Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color)
            };
            ui.painter()
                .rect_stroke(rect, 2.0, edge, StrokeKind::Inside);
            let label = format!("Swatch {}", swatch.name);
            response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, &label));
            let tip = format!(
                "{} ({})",
                swatch.name,
                photogon_core::color::to_hex(swatch.color)
            );
            let response = response.on_hover_text(tip);
            let mut color = swatch.color;
            if color_picker::deliver(ui.ctx(), edit_id(i), &mut color) {
                recolored = Some((i, color));
            }
            if response.clicked() {
                pick = Some((swatch.color, alt_held(ui)));
            }
            response.context_menu(|ui| {
                if ui.button("Use as background").clicked() {
                    pick = Some((swatch.color, true));
                    ui.close();
                }
                if ui.button("Change Color…").clicked() {
                    let ctx = ui.ctx().clone();
                    color_picker::open(&ctx, edit_id(i), &swatch.name, swatch.color, false);
                    ui.close();
                }
                if ui.button("Delete swatch").clicked() {
                    remove = Some(i);
                    ui.close();
                }
            });
        }
    });
    if let Some((i, color)) = recolored {
        app.swatches.recolor(i, color);
    } else if !color_picker::is_open(ui.ctx())
        && let Some(note) = app.swatches.settle()
    {
        app.status = note;
    }
    if let Some((color, background)) = pick {
        if background {
            app.background = color;
        } else {
            app.foreground = color;
        }
    }
    if let Some(i) = remove
        && let Some(note) = app.swatches.remove(i)
    {
        app.status = note;
    }
    keeping(app, ui);
}

/// What a swatch goes by in the Color Picker while its color is changed.
fn edit_id(index: usize) -> egui::Id {
    egui::Id::unique("edit-swatch").with(index)
}

/// Whether Alt was held for the click this frame.
fn alt_held(ui: &Ui) -> bool {
    ui.input(|i| {
        i.modifiers.alt
            || i.events
                .iter()
                .any(|e| matches!(e, egui::Event::PointerButton { modifiers, .. } if modifiers.alt))
    })
}

fn keeping(app: &mut PhotogonApp, ui: &mut Ui) {
    ui.horizontal(|ui| {
        let label = ui.label("Swatch name");
        ui.add(
            TextEdit::singleline(&mut app.swatches.name)
                .desired_width(100.0)
                .hint_text("Name"),
        )
        .labelled_by(label.id);
    });
    ui.horizontal_wrapped(|ui| {
        if ui
            .button("Add foreground")
            .on_hover_text("Keeps the foreground color as a new swatch")
            .clicked()
        {
            let name = std::mem::take(&mut app.swatches.name);
            if let Some(note) = app.swatches.add(app.foreground, &name) {
                app.status = note;
            }
        }
        // Resetting throws the person's own swatches away, so it asks twice.
        let id = ui.make_persistent_id("reset-swatches");
        let armed = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
        let text = if armed {
            "Click again to reset"
        } else {
            "Reset swatches"
        };
        if ui.add(Button::new(text)).clicked() {
            if armed && let Some(note) = app.swatches.reset() {
                app.status = note;
            }
            ui.data_mut(|d| d.insert_temp(id, !armed));
        }
    });
    ui.weak("Swatches are saved on disk and shared by every document.");
}
