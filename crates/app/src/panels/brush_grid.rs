//! Brush tips as a grid of thumbnails under their folders, for the brush
//! picker and Brush Settings.

use egui::{
    Align2, CollapsingHeader, Color32, FontId, Image, Rect, Response, Sense, Stroke, StrokeKind,
    Ui, pos2, vec2,
};
use photogon_core::paint::preset::BrushPreset;

use super::brush_preview::tip_of;
use crate::app::PhotogonApp;
use crate::brushes::Listed;
use crate::theme;

const CELL: egui::Vec2 = vec2(38.0, 46.0);

/// Shows every brush. `salt` keeps two grids on screen apart. Returns the
/// brush that was clicked, and whether it was a double click.
pub fn show(app: &mut PhotogonApp, ui: &mut Ui, salt: &str) -> Option<(BrushPreset, bool)> {
    let mut picked = None;
    for (folder, brushes) in app.brushes.folders() {
        if brushes.is_empty() {
            continue;
        }
        CollapsingHeader::new(&folder)
            .id_salt((salt, &folder))
            .default_open(true)
            .show_unindented(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
                let room = ((ui.available_width() + 3.0) / (CELL.x + 3.0)) as usize;
                for row in brushes.chunks(room.max(1)) {
                    ui.horizontal(|ui| {
                        for listed in row {
                            let response = cell(app, ui, listed);
                            if response.clicked() {
                                let twice = response.double_clicked();
                                picked = Some((listed.preset.clone(), twice));
                            }
                        }
                    });
                }
            });
    }
    picked
}

fn cell(app: &mut PhotogonApp, ui: &mut Ui, listed: &Listed) -> Response {
    let (rect, response) = ui.allocate_exact_size(CELL, Sense::click());
    let preset = &listed.preset;
    let on = app.brushes.chosen.as_deref() == Some(&preset.name);
    let name = format!("Tip {}", preset.name);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &name));
    if ui.is_rect_visible(rect) {
        let picture = Rect::from_min_size(rect.min + vec2(3.0, 2.0), vec2(32.0, 32.0));
        let tip = tip_of(app, ui.ctx(), listed);
        ui.painter()
            .rect_filled(picture, 2.0, Color32::from_gray(235));
        Image::new((tip, picture.size())).paint_at(ui, picture);
        if on || response.hovered() {
            let color = if on {
                theme::accent()
            } else {
                theme::text_dim()
            };
            let edge = Stroke::new(2.0, color);
            ui.painter()
                .rect_stroke(picture, 2.0, edge, StrokeKind::Outside);
        }
        ui.painter().text(
            pos2(rect.center().x, rect.bottom()),
            Align2::CENTER_BOTTOM,
            format!("{:.0}", preset.settings.size),
            FontId::proportional(9.5),
            theme::text_dim(),
        );
    }
    response.on_hover_text(&preset.name)
}
