//! The large windows: the picture on the left and many settings on the
//! right. Filter Gallery and the Camera Raw Filter have one.

use egui::{Align2, Context, ScrollArea, Window, vec2};
use photogon_core::filter::Filter;
use photogon_core::filter::fx::FxKind;

use super::effect::{Effect, EffectDialog, controls, pane, preview_box};
use crate::app::PhotogonApp;

const SETTINGS: f32 = 310.0;
/// The list of effects in the gallery.
const LIST: f32 = 250.0;

pub fn wanted(effect: &Effect) -> bool {
    match effect {
        Effect::Stack(_) => true,
        Effect::Filter(Filter::Fx(fx)) => fx.kind == FxKind::CameraRaw,
        _ => false,
    }
}

/// The window's layer, and which button was pressed.
type Answer = (Option<egui::LayerId>, Option<bool>);

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut EffectDialog) -> Answer {
    let room = ctx.content_rect().size() - vec2(70.0, 90.0);
    let list = if matches!(d.effect, Effect::Stack(_)) {
        LIST + 12.0
    } else {
        0.0
    };
    let pane_size = vec2(
        (room.x - SETTINGS - list - 40.0).clamp(240.0, 1500.0),
        (room.y - 50.0).clamp(240.0, 1100.0),
    );
    if d.pane.is_new() {
        d.pane.fit = true;
    }
    d.pane.size = pane_size;
    let mut choice = None;
    let window = Window::new(d.title)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            let tall = pane_size.y + 26.0;
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(pane_size.x);
                    pane(app, ui, d);
                });
                if let Effect::Stack(g) = &mut d.effect {
                    let base = app.preview.as_ref().map(|p| &p.base);
                    let colors = app.tab().map(|t| t.colors()).unwrap_or_default();
                    let stale = &mut d.stale;
                    ui.vertical(|ui| {
                        ui.set_width(LIST);
                        ScrollArea::vertical()
                            .id_salt("gallery-list")
                            .max_height(tall)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                *stale |= super::gallery_tiles::list(ui, g, base, &colors)
                            });
                    });
                }
                ui.vertical(|ui| {
                    ui.set_width(SETTINGS);
                    ui.set_min_height(tall);
                    ui.horizontal(|ui| {
                        if ui.button("OK").clicked() {
                            choice = Some(true);
                        }
                        if ui.button("Cancel").clicked() {
                            choice = Some(false);
                        }
                        preview_box(app, ui, d);
                    });
                    ui.separator();
                    ScrollArea::vertical()
                        .id_salt("workbench-settings")
                        .max_height(tall - 36.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| controls(ui, d));
                });
            });
        });
    (window.map(|w| w.response.layer_id), choice)
}
