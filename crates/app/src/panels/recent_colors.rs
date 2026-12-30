//! The colors used last. The Color Picker, the Color panel and Swatches show
//! the same ones.

use egui::{Context, Sense, Stroke, StrokeKind, Ui, WidgetInfo, vec2};
use photogon_core::Rgba8;
use photogon_core::color::{BLACK, WHITE, to_hex};

use super::color::to_color32;
use crate::app::PhotogonApp;
use crate::theme;

/// How many are kept.
pub const MOST: usize = 28;
const SIDE: f32 = 16.0;
const GAP: f32 = 3.0;

/// The height of `rows` rows.
pub fn height(rows: usize) -> f32 {
    rows as f32 * (SIDE + GAP)
}

/// Puts a color first.
pub fn remember(all: &mut Vec<Rgba8>, color: Rgba8) {
    let color = [color[0], color[1], color[2], 255];
    all.retain(|c| *c != color);
    all.insert(0, color);
    all.truncate(MOST);
}

/// Rows of small squares, the newest first. The one that was clicked.
pub fn rows(ui: &mut Ui, all: &[Rgba8], rows: usize) -> Option<Rgba8> {
    let across = ((ui.available_width() + GAP) / (SIDE + GAP))
        .floor()
        .max(1.0) as usize;
    let mut picked = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = vec2(GAP, GAP);
        for row in 0..rows {
            ui.horizontal(|ui| {
                ui.spacing_mut().interact_size.y = SIDE;
                for i in row * across..(row + 1) * across {
                    square(ui, all.get(i).copied(), &mut picked);
                }
            });
        }
    });
    picked
}

fn square(ui: &mut Ui, color: Option<Rgba8>, picked: &mut Option<Rgba8>) {
    let Some(color) = color else {
        // The room for colors still to come.
        let (rect, _) = ui.allocate_exact_size(vec2(SIDE, SIDE), Sense::hover());
        let edge = Stroke::new(1.0, theme::border());
        ui.painter()
            .rect_stroke(rect, 3.0, edge, StrokeKind::Inside);
        return;
    };
    let (rect, response) = ui.allocate_exact_size(vec2(SIDE, SIDE), Sense::click());
    let name = format!("Recent color {}", to_hex(color));
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, &name));
    ui.painter().rect_filled(rect, 3.0, to_color32(color));
    let edge = if response.hovered() {
        Stroke::new(1.5, theme::text())
    } else {
        Stroke::new(1.0, theme::border())
    };
    ui.painter()
        .rect_stroke(rect, 3.0, edge, StrokeKind::Inside);
    if response.on_hover_text(name).clicked() {
        *picked = Some(color);
    }
}

impl PhotogonApp {
    /// Keeps the foreground color once it has settled on a new one. Black and
    /// white are always at hand, and swapping the two brings nothing new.
    pub(crate) fn follow_recent_colors(&mut self, ctx: &Context) {
        let busy = ctx.input(|i| i.pointer.any_down()) || crate::color_picker::is_open(ctx);
        let now = self.foreground;
        if busy || self.last_foreground == Some(now) {
            return;
        }
        let first = self.last_foreground.is_none();
        let kept = self.settings.recent_colors.contains(&now);
        if !first && now != BLACK && now != WHITE && !kept {
            remember(&mut self.settings.recent_colors, now);
        }
        self.last_foreground = Some(now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_color_comes_first_and_only_once() {
        let mut all = Vec::new();
        for i in 0..40u8 {
            remember(&mut all, [i, 0, 0, 255]);
        }
        assert_eq!(all.len(), MOST);
        remember(&mut all, [20, 0, 0, 90]);
        assert_eq!(all[0], [20, 0, 0, 255], "opacity is not part of it");
        assert_eq!(all.iter().filter(|c| c[0] == 20).count(), 1);
    }
}
