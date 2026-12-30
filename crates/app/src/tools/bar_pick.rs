//! Options bar entries for the 0.2 selection tools and the Adjustment Brush.

use crate::widgets::Slider;
use egui::{ComboBox, DragValue, Ui};
use photogon_ai::Model;

use super::bar::percent;
use super::bar_select::{OPERATIONS, edge, feather, operations, refine_button, subject_button};
use super::pick::AdjustKind;
use super::{Tool, adjust_brush};
use crate::app::PhotogonApp;

fn whole(
    ui: &mut Ui,
    label: &str,
    value: &mut u32,
    range: std::ops::RangeInclusive<u32>,
    unit: &str,
) {
    let text = ui.label(label);
    ui.add(DragValue::new(value).range(range).suffix(unit))
        .labelled_by(text.id);
}

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let tool = app.tools.current;
    let o = &mut app.tools.options;
    match tool {
        Tool::MagneticLasso => {
            operations(ui, &mut o.select_op, &OPERATIONS);
            edge(ui, o, true);
            whole(ui, "Width", &mut o.pick.lasso_width, 1..=256, " px");
            whole(ui, "Contrast", &mut o.pick.lasso_contrast, 1..=100, "%");
            whole(ui, "Frequency", &mut o.pick.lasso_frequency, 1..=200, "");
            refine_button(app, ui);
            crate::widgets::hint(
                ui,
                "Click to start and fasten, Enter or double-click to close",
            );
        }
        Tool::QuickSelect | Tool::SelectionBrush => {
            // A brush has nothing to intersect with.
            operations(ui, &mut o.pick.quick_op, &OPERATIONS[..3]);
            let label = ui.label("Size");
            ui.add(Slider::new(&mut o.pick.quick_size, 2.0..=400.0).suffix(" px"))
                .labelled_by(label.id);
            if tool == Tool::QuickSelect {
                ui.checkbox(&mut o.pick.quick_all_layers, "Sample All Layers");
                ui.checkbox(&mut o.pick.quick_enhance, "Enhance Edge")
                    .on_hover_text("Fits the new edge to the picture and smooths it");
                whole(ui, "Tolerance", &mut o.pick.quick_tolerance, 1..=100, "%");
                whole(ui, "Edge", &mut o.pick.quick_edge, 1..=100, "%");
            }
            feather(ui, o);
            subject_button(app, ui);
            refine_button(app, ui);
            crate::widgets::hint(
                ui,
                "Basic: color and edge based, no trained model. Alt takes away",
            );
        }
        Tool::ObjectSelect => {
            operations(ui, &mut o.select_op, &OPERATIONS);
            let model = app.model(Model::Object).is_some();
            let o = &mut app.tools.options.pick;
            let mode = ui.label("Mode");
            let name = |lasso| if lasso { "Lasso" } else { "Rectangle" };
            ComboBox::from_id_salt("object-mode")
                .selected_text(name(o.object_lasso))
                .show_ui(ui, |ui| {
                    for lasso in [false, true] {
                        ui.selectable_value(&mut o.object_lasso, lasso, name(lasso));
                    }
                })
                .response
                .labelled_by(mode.id);
            ui.checkbox(&mut o.object_all_layers, "Sample All Layers");
            ui.checkbox(&mut o.object_hard, "Hard Edge")
                .on_hover_text("Leaves out soft pixels along the edge");
            if model {
                ui.checkbox(&mut app.tools.options.pick.finder, "Object Finder")
                    .on_hover_text("Shows the object under the pointer; click to select it");
            }
            subject_button(app, ui);
            refine_button(app, ui);
            let hint = match (model, app.is_looking_for_objects()) {
                (true, true) => "Looking at the picture…",
                (true, false) => "Click an object, or drag around it",
                (false, _) => "Basic: drag around the object (goes by color and edges)",
            };
            crate::widgets::hint(ui, hint);
        }
        Tool::AdjustBrush => adjustment(app, ui),
        _ => {}
    }
}

fn adjustment(app: &mut PhotogonApp, ui: &mut Ui) {
    let changed = {
        let o = &mut app.tools.options.pick;
        ComboBox::from_id_salt("adjust-kind")
            .selected_text(o.adjust_kind.label())
            .show_ui(ui, |ui| {
                for (kind, name) in AdjustKind::ALL {
                    ui.selectable_value(&mut o.adjust_kind, kind, name);
                }
            });
        let label = ui.label("Amount");
        let slider = ui
            .add(Slider::new(&mut o.adjust_amount, -100..=100))
            .labelled_by(label.id);
        let changed = slider.drag_stopped() || (slider.changed() && !slider.dragged());
        let size = ui.label("Size");
        ui.add(
            Slider::new(&mut o.adjust_size, 2.0..=1000.0)
                .logarithmic(true)
                .suffix(" px"),
        )
        .labelled_by(size.id);
        percent(ui, "Hardness", &mut o.adjust_hardness);
        changed
    };
    if changed {
        adjust_brush::set_amount(app);
    }
    crate::widgets::hint(ui, "Paints into an adjustment layer's mask. Alt rubs out");
}
