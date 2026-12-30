//! Options bar entries that the selection tools share, and the bars of the
//! marquees, the lassos and the Magic Wand.

use egui::{Button, Checkbox, ComboBox, DragValue, Ui};
use photogon_ai::Model;
use photogon_core::select::SelectOp;

use super::pick::{MarqueeStyle, PickOptions};
use super::{Options, Tool};
use crate::app::PhotogonApp;
use crate::commands::Command;
use crate::icons::{self, Icon};

pub(super) const OPERATIONS: [(SelectOp, Icon, &str); 4] = [
    (SelectOp::Replace, Icon::SelNew, "New Selection"),
    (SelectOp::Add, Icon::SelAdd, "Add to Selection (Shift)"),
    (
        SelectOp::Subtract,
        Icon::SelSub,
        "Subtract from Selection (Alt)",
    ),
    (
        SelectOp::Intersect,
        Icon::SelInt,
        "Intersect with Selection (Shift+Alt)",
    ),
];

/// What a new shape does to the selection there is, as a row of buttons.
pub(super) fn operations(ui: &mut Ui, op: &mut SelectOp, offered: &[(SelectOp, Icon, &str)]) {
    ui.spacing_mut().item_spacing.x = 2.0;
    for &(value, icon, tip) in offered {
        if icons::button(ui, icon, tip, *op == value, 24.0).clicked() {
            *op = value;
        }
    }
    ui.spacing_mut().item_spacing.x = 6.0;
    ui.separator();
}

pub(super) fn feather(ui: &mut Ui, o: &mut Options) {
    let label = ui.label("Feather");
    let feather = DragValue::new(&mut o.feather)
        .range(0.0..=250.0)
        .suffix(" px")
        .max_decimals(1);
    ui.add(feather).labelled_by(label.id);
}

/// Feather and Anti-alias. A shape made of whole pixels has no edge to
/// soften, so there the tick box is greyed out.
pub(super) fn edge(ui: &mut Ui, o: &mut Options, curved: bool) {
    feather(ui, o);
    let tick = Checkbox::new(&mut o.anti_alias, "Anti-alias");
    ui.add_enabled(curved, tick)
        .on_disabled_hover_text("Straight up-and-down edges have nothing to smooth.");
}

fn run_button(app: &mut PhotogonApp, ui: &mut Ui, command: Command, text: &str, tip: &str) {
    let button = ui.add_enabled(command.enabled(app), Button::new(text));
    let tip = crate::settings::keys(tip);
    if button
        .on_hover_text(tip.as_str())
        .on_disabled_hover_text(tip)
        .clicked()
    {
        let ctx = ui.ctx().clone();
        app.run(&ctx, command);
    }
}

pub(super) fn refine_button(app: &mut PhotogonApp, ui: &mut Ui) {
    let tip = "Refine the edge of the selection (Ctrl+Alt+R). Basic: no trained model.";
    run_button(app, ui, Command::SelectAndMask, "Select and Mask…", tip);
}

pub(super) fn subject_button(app: &mut PhotogonApp, ui: &mut Ui) {
    let tip = match app.model(Model::Subject) {
        Some(_) => "Selects the main subject, found by the model BiRefNet lite.",
        None => "Selects what stands out most in the picture. Basic: no trained model.",
    };
    run_button(app, ui, Command::SelectSubject, "Select Subject", tip);
}

/// Normal, Fixed Ratio or Fixed Size, and the width and height the last two
/// go by.
fn style(ui: &mut Ui, o: &mut PickOptions) {
    let names = [
        (MarqueeStyle::Normal, "Normal"),
        (MarqueeStyle::FixedRatio, "Fixed Ratio"),
        (MarqueeStyle::FixedSize, "Fixed Size"),
    ];
    let shown = names.iter().find(|n| n.0 == o.marquee).map_or("", |n| n.1);
    let label = ui.label("Style");
    ComboBox::from_id_salt("marquee-style")
        .selected_text(shown)
        .show_ui(ui, |ui| {
            for (style, name) in names {
                ui.selectable_value(&mut o.marquee, style, name);
            }
        })
        .response
        .labelled_by(label.id);
    ui.add_enabled_ui(o.marquee != MarqueeStyle::Normal, |ui| {
        let sized = o.marquee == MarqueeStyle::FixedSize;
        let side = |ui: &mut Ui, name: &str, ratio: &mut f32, pixels: &mut u32| {
            let label = ui.label(name);
            let drag = if sized {
                DragValue::new(pixels).range(1..=30000).suffix(" px")
            } else {
                DragValue::new(ratio).range(0.1..=1000.0).max_decimals(2)
            };
            ui.add(drag).labelled_by(label.id);
        };
        side(ui, "Width", &mut o.ratio.0, &mut o.fixed_size.0);
        let tip = "Swap width and height";
        if icons::button(ui, Icon::Swap, tip, false, 22.0).clicked() {
            if sized {
                o.fixed_size = (o.fixed_size.1, o.fixed_size.0);
            } else {
                o.ratio = (o.ratio.1, o.ratio.0);
            }
        }
        side(ui, "Height", &mut o.ratio.1, &mut o.fixed_size.1);
    });
}

pub(super) fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let tool = app.tools.current;
    let o = &mut app.tools.options;
    operations(ui, &mut o.select_op, &OPERATIONS);
    match tool {
        Tool::Wand => {
            super::bar::sample_size(ui, o);
            let label = ui.label("Tolerance");
            ui.add(DragValue::new(&mut o.wand.tolerance))
                .labelled_by(label.id);
            ui.checkbox(&mut o.anti_alias, "Anti-alias");
            ui.checkbox(&mut o.wand.contiguous, "Contiguous");
            ui.checkbox(&mut o.wand.all_layers, "Sample All Layers");
            subject_button(app, ui);
        }
        Tool::RectSelect | Tool::EllipseSelect => {
            edge(ui, o, tool == Tool::EllipseSelect);
            style(ui, &mut o.pick);
        }
        Tool::SingleRow | Tool::SingleColumn => edge(ui, o, false),
        _ => edge(ui, o, true),
    }
    refine_button(app, ui);
    let shown = &mut app.tools.options.transform.controls;
    ui.checkbox(shown, "Show Transform Controls")
        .on_hover_text("Handles on the selection, to scale and turn it at any time");
}
