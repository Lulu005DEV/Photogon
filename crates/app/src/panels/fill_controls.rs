//! The settings of a fill layer: colour, gradient or pattern.

use egui::Ui;
use photogon_core::Rgba8;
use photogon_core::fill::{ColorRamp, Fill, GradientFill, Pattern, PatternFill};

use crate::dialogs::{style_pattern, style_widgets as widgets};

/// Which kind of fill, and its settings. `fg` and `bg` are the colours a
/// switch to a new kind starts from.
pub fn controls(ui: &mut Ui, fill: &mut Fill, library: &[Pattern], fg: Rgba8, bg: Rgba8) {
    ui.horizontal(|ui| {
        let kind = fill.label();
        if ui.selectable_label(kind == "Color", "Color").clicked() && kind != "Color" {
            *fill = Fill::Solid(fg);
        }
        if ui
            .selectable_label(kind == "Gradient", "Gradient")
            .clicked()
            && kind != "Gradient"
        {
            let ramp = ColorRamp::two(fg, bg);
            *fill = Fill::Gradient(GradientFill {
                ramp,
                ..GradientFill::default()
            });
        }
        if ui.selectable_label(kind == "Pattern", "Pattern").clicked() && kind != "Pattern" {
            *fill = Fill::Pattern(PatternFill::default());
        }
    });
    match fill {
        Fill::Solid(color) => widgets::color(ui, "Color", color),
        Fill::Gradient(g) => widgets::gradient(ui, "Gradient", g),
        Fill::Pattern(p) => style_pattern::pattern(ui, "Pattern", p, library),
    }
}
