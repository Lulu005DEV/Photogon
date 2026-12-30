//! Colour panel controls for the modes that are not free RGB.

use egui::{Color32, Sense, Stroke, Ui, vec2};
use photogon_core::Rgba8;
use photogon_core::mode::Palette;

/// One brightness slider, for Grayscale, Bitmap and Duotone.
pub fn gray_slider(ui: &mut Ui, color: &mut Rgba8, steps_only: bool) {
    if steps_only {
        ui.horizontal(|ui| {
            for (name, value) in [("Black", 0u8), ("White", 255)] {
                if ui.button(name).clicked() {
                    *color = [value, value, value, 255];
                }
            }
        });
        return;
    }
    let mut percent = f32::from(color[0]) / 255.0 * 100.0;
    if ui
        .add(
            crate::widgets::Slider::new(&mut percent, 0.0..=100.0)
                .text("Brightness")
                .suffix("%"),
        )
        .changed()
    {
        let v = (percent / 100.0 * 255.0 + 0.5) as u8;
        *color = [v, v, v, 255];
    }
}

/// The colour table as a grid of swatches to pick from.
pub fn palette_grid(ui: &mut Ui, palette: &Palette, color: &mut Rgba8) {
    let side = 14.0;
    ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
    ui.horizontal_wrapped(|ui| {
        for &[r, g, b] in palette.colors() {
            let (rect, response) = ui.allocate_exact_size(vec2(side, side), Sense::click());
            ui.painter()
                .rect_filled(rect, 1.0, Color32::from_rgb(r, g, b));
            if *color == [r, g, b, 255] {
                ui.painter().rect_stroke(
                    rect,
                    1.0,
                    Stroke::new(2.0, Color32::WHITE),
                    egui::StrokeKind::Outside,
                );
            }
            if response
                .on_hover_text(format!("#{r:02X}{g:02X}{b:02X}"))
                .clicked()
            {
                *color = [r, g, b, 255];
            }
        }
    });
}
