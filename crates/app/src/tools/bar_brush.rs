//! The brush part of the options bars: size, edge, mode, strength and the
//! buttons that hand size and opacity to the pen.

use crate::widgets::Slider;
use egui::{ComboBox, DragValue, Ui};
use photogon_core::blend::BlendMode;
use photogon_core::paint::{BrushSettings, Place};

use crate::icons::{self, Icon};

/// A 0..1 value shown as a percentage.
pub fn percent(ui: &mut Ui, label: &str, value: &mut f32) {
    let text = ui.label(label);
    let mut shown = *value * 100.0;
    let drag = DragValue::new(&mut shown)
        .range(1.0..=100.0)
        .suffix("%")
        .max_decimals(0);
    if ui.add(drag).labelled_by(text.id).changed() {
        *value = shown / 100.0;
    }
}

/// The same for a value that may be nothing.
pub fn portion(ui: &mut Ui, label: &str, value: &mut f32) {
    let text = ui.label(label);
    let mut shown = *value * 100.0;
    let drag = DragValue::new(&mut shown)
        .range(0.0..=100.0)
        .suffix("%")
        .max_decimals(0);
    if ui.add(drag).labelled_by(text.id).changed() {
        *value = shown / 100.0;
    }
}

/// A label and a drop-down list for one of a few values.
pub fn pick<T: PartialEq + Copy>(ui: &mut Ui, label: &str, value: &mut T, options: &[(T, &str)]) {
    let text = ui.label(label);
    let shown = options.iter().find(|o| o.0 == *value).map_or("", |o| o.1);
    ComboBox::from_id_salt(("bar-pick", label))
        .selected_text(shown)
        .show_ui(ui, |ui| {
            for (v, name) in options {
                ui.selectable_value(value, *v, *name);
            }
        })
        .response
        .labelled_by(text.id);
}

/// Which painting tool the bar is for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Brush,
    Pencil,
    Eraser,
    /// Clone Stamp, Pattern Stamp and History Brush.
    Copy,
    /// Tools with their own idea of a mode: Healing and Art History Brush.
    Plain,
    /// Blur and Sharpen: opacity is their strength.
    Effect,
    /// Dodge and Burn: opacity is their exposure.
    Exposure,
    /// Sponge: opacity is its flow.
    Sponge,
    /// Smudge, Spot Healing and Remove: only size and edge.
    Smear,
    /// The Mixer Brush has its own settings after the edge.
    Mixer,
}

pub fn blend_mode(ui: &mut Ui, mode: &mut BlendMode) {
    let text = ui.label("Mode");
    ComboBox::from_id_salt("brush-mode")
        .selected_text(mode.label())
        .height(420.0)
        .show_ui(ui, |ui| {
            crate::widgets::blend_modes(ui, mode, false);
        })
        .response
        .labelled_by(text.id);
}

/// The same with Behind and Clear, which only tools that paint have.
fn brush_mode(ui: &mut Ui, settings: &mut BrushSettings) {
    let text = ui.label("Mode");
    let shown = match settings.place {
        Place::Over => settings.blend.label(),
        Place::Behind => "Behind",
        Place::Clear => "Clear",
    };
    ComboBox::from_id_salt("brush-mode")
        .selected_text(shown)
        .height(420.0)
        .show_ui(ui, |ui| {
            crate::widgets::paint_modes(ui, &mut settings.blend, &mut settings.place);
        })
        .response
        .labelled_by(text.id);
}

/// A button that lets the pen's pressure set something.
fn pressure(ui: &mut Ui, icon: Icon, tip: &str, on: &mut bool) {
    if icons::button(ui, icon, tip, *on, 24.0).clicked() {
        *on = !*on;
    }
}

pub fn brush(ui: &mut Ui, settings: &mut BrushSettings, kind: Kind) {
    let label = ui.label("Size");
    let size = Slider::new(&mut settings.size, 1.0..=2000.0)
        .logarithmic(true)
        .suffix(" px")
        .max_decimals(0);
    ui.add(size).labelled_by(label.id);
    let penned = matches!(
        kind,
        Kind::Brush | Kind::Pencil | Kind::Eraser | Kind::Mixer
    );
    if penned {
        let tip = "Pressure for Size";
        pressure(ui, Icon::PenSize, tip, &mut settings.pressure_size);
    }
    if kind != Kind::Pencil {
        percent(ui, "Hardness", &mut settings.hardness);
    }
    match kind {
        Kind::Effect => return percent(ui, "Strength", &mut settings.opacity),
        Kind::Exposure => return percent(ui, "Exposure", &mut settings.opacity),
        Kind::Sponge => return percent(ui, "Flow", &mut settings.opacity),
        Kind::Smear | Kind::Mixer => return,
        _ => {}
    }
    if matches!(kind, Kind::Brush | Kind::Pencil | Kind::Copy) {
        brush_mode(ui, settings);
    }
    percent(ui, "Opacity", &mut settings.opacity);
    if penned {
        let tip = "Pressure for Opacity";
        pressure(ui, Icon::PenOpacity, tip, &mut settings.pressure_opacity);
    }
    if kind != Kind::Pencil {
        percent(ui, "Flow", &mut settings.flow);
    }
    if kind == Kind::Brush {
        let on = settings.build_up;
        let button = icons::button(ui, Icon::Airbrush, "Airbrush", on, 26.0)
            .on_hover_text("Paint keeps building up while the pointer is held still");
        if button.clicked() {
            settings.build_up = !on;
        }
    }
    if matches!(kind, Kind::Brush | Kind::Pencil | Kind::Eraser) {
        smoothing(ui, settings);
    }
}

/// How much the line is smoothed, and a menu with the ways.
pub fn smoothing(ui: &mut Ui, settings: &mut BrushSettings) {
    let label = ui.label("Smoothing");
    let mut shown = settings.smoothing * 100.0;
    let drag = DragValue::new(&mut shown)
        .range(0.0..=100.0)
        .suffix("%")
        .max_decimals(0);
    if ui.add(drag).labelled_by(label.id).changed() {
        settings.smoothing = shown / 100.0;
    }
    let gear = icons::button(ui, Icon::Gear, "Smoothing Options", false, 24.0);
    egui::Popup::menu(&gear)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| super::following::ways(ui, settings));
}
