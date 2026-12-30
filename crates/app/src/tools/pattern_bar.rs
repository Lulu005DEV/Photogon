//! The options bars of the Paint Bucket and the Pattern Stamp.

use egui::{ComboBox, DragValue, Ui};
use photogon_core::fill::Builtin;

use super::bar::{Kind, blend_mode, brush, percent};
use crate::app::PhotogonApp;
use crate::patterns::PatternChoice;

pub fn fill(app: &mut PhotogonApp, ui: &mut Ui) {
    let o = &mut app.tools.options;
    ui.checkbox(&mut o.fill_pattern, "Pattern")
        .on_hover_text("Off: pours the foreground color");
    blend_mode(ui, &mut o.fill_blend);
    percent(ui, "Opacity", &mut o.fill_opacity);
    let label = ui.label("Tolerance");
    ui.add(DragValue::new(&mut o.flood.tolerance))
        .labelled_by(label.id);
    ui.checkbox(&mut o.fill_anti_alias, "Anti-alias");
    ui.checkbox(&mut o.flood.contiguous, "Contiguous");
    ui.checkbox(&mut o.flood.all_layers, "All layers");
    if o.fill_pattern {
        choose(app, ui);
        scale(app, ui);
    }
}

pub fn stamp(app: &mut PhotogonApp, ui: &mut Ui) {
    brush(ui, &mut app.tools.options.pattern_brush, Kind::Copy);
    ui.checkbox(&mut app.tools.options.pattern_aligned, "Aligned")
        .on_hover_text("Off: the pattern starts again where each stroke begins");
    choose(app, ui);
    scale(app, ui);
    ui.checkbox(
        &mut app.tools.options.pattern_impressionist,
        "Impressionist",
    )
    .on_hover_text("Paints the pattern in daubs of single colors");
}

fn scale(app: &mut PhotogonApp, ui: &mut Ui) {
    let label = ui.label("Scale");
    let drag = DragValue::new(&mut app.tools.options.pattern_scale)
        .range(5.0..=1000.0)
        .suffix("%")
        .max_decimals(0);
    ui.add(drag).labelled_by(label.id);
}

/// The drop-down of built-in and saved patterns.
pub fn choose(app: &mut PhotogonApp, ui: &mut Ui) {
    let label = ui.label("Pattern");
    let shown = match &app.tools.options.pattern {
        PatternChoice::Builtin(b) => b.name().to_owned(),
        PatternChoice::Saved(name) => name.clone(),
    };
    let saved: Vec<String> = app.patterns.saved.iter().map(|p| p.name.clone()).collect();
    let choice = &mut app.tools.options.pattern;
    ComboBox::from_id_salt("pattern-choice")
        .selected_text(shown)
        .show_ui(ui, |ui| {
            for (b, name) in Builtin::ALL {
                ui.selectable_value(choice, PatternChoice::Builtin(b), name);
            }
            for name in saved {
                ui.selectable_value(choice, PatternChoice::Saved(name.clone()), name);
            }
        })
        .response
        .labelled_by(label.id);
}
