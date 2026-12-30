//! Choosing a pattern by its picture, and how it lies.

use egui::{ColorImage, Popup, PopupCloseBehavior, TextureHandle, TextureOptions, Ui, vec2};
use photogon_core::fill::{Builtin, Pattern, PatternFill, PatternRef};

use super::fields::row;
use super::widgets::angle;
use crate::widgets::Slider;

/// The longest side of a pattern's picture, in its own pixels.
const MOST: u32 = 128;

/// A picture of the pattern's upper left corner, made once and kept.
fn picture(ui: &Ui, tile: &Pattern) -> TextureHandle {
    let id = egui::Id::unique(("pattern-picture", tile.id, &tile.name, tile.w, tile.h));
    if let Some(made) = ui.data(|d| d.get_temp(id)) {
        return made;
    }
    let side = MOST.min(tile.w.max(1) * 4).min(tile.h.max(1) * 4).max(32);
    let mut raw = Vec::with_capacity((side * side * 4) as usize);
    for y in 0..side {
        for x in 0..side {
            let at = (y % tile.h) * tile.w + x % tile.w;
            raw.extend(tile.pixels[at as usize]);
        }
    }
    let size = [side as usize, side as usize];
    let image = ColorImage::from_rgba_unmultiplied(size, &raw);
    let texture = ui
        .ctx()
        .load_texture("pattern-picture", image, TextureOptions::LINEAR);
    ui.data_mut(|d| d.insert_temp(id, texture.clone()));
    texture
}

fn button(ui: &mut Ui, tile: &Pattern, side: f32, chosen: bool) -> egui::Response {
    let texture = picture(ui, tile);
    let image = egui::Image::new((texture.id(), vec2(side, side)));
    let response = ui.add(egui::Button::image(image).selected(chosen));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &tile.name));
    response.on_hover_text(&tile.name)
}

pub fn pattern(ui: &mut Ui, label: &str, p: &mut PatternFill, library: &[Pattern]) {
    let all: Vec<(PatternRef, Pattern)> = Builtin::ALL
        .iter()
        .map(|b| (PatternRef::Builtin(b.0), b.0.pattern()))
        .chain(library.iter().map(|d| (PatternRef::Doc(d.id), d.clone())))
        .collect();
    let now = all.iter().find(|a| a.0 == p.pattern).map(|a| &a.1);
    row(ui, label, |ui| {
        let open = match now {
            Some(tile) => button(ui, tile, 40.0, false),
            None => ui.button("Missing pattern"),
        };
        Popup::menu(&open)
            .id(open.id.with("patterns"))
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_width(236.0);
                egui::ScrollArea::vertical()
                    .max_height(260.0)
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for (which, tile) in &all {
                                let chosen = *which == p.pattern;
                                if button(ui, tile, 36.0, chosen).clicked() {
                                    p.pattern = *which;
                                    ui.close();
                                }
                            }
                        });
                    });
            });
        if let Some(tile) = now {
            ui.weak(&tile.name);
        }
        open
    });
    angle(ui, "Pattern angle", &mut p.angle);
    ui.add(
        Slider::new(&mut p.scale, 1.0..=1000.0)
            .clamping(egui::SliderClamping::Edits)
            .logarithmic(true)
            .max_decimals(0)
            .suffix("%")
            .text("Pattern scale"),
    );
    let mut linked = !p.unlinked;
    ui.horizontal(|ui| {
        if ui
            .checkbox(&mut linked, "Link with Layer")
            .on_hover_text("The pattern goes along when the layer is moved")
            .changed()
        {
            p.unlinked = !linked;
        }
        if ui
            .add_enabled(p.phase != (0, 0), egui::Button::new("Snap to Origin"))
            .on_hover_text("Puts a corner of the pattern back where it starts")
            .clicked()
        {
            p.phase = (0, 0);
        }
    });
}
