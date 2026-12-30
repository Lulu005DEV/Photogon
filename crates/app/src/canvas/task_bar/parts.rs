//! What the task bar holds for each thing it can be about.

use egui::{Popup, Ui};

use super::About;
use crate::app::PhotogonApp;
use crate::color_picker::color_box;
use crate::commands::Command;
use crate::icons::{self, Icon};
use crate::panels::dynamic_text;
use crate::panels::text::compact;
use crate::panels::type_fields::Measure;
use crate::tools::text_format::{self, Change};
use crate::tools::{self, crop, crop_options, shape_looks};

const SIDE: f32 = 26.0;

/// A command as a picture with its name in the tooltip.
fn button(app: &mut PhotogonApp, ui: &mut Ui, icon: Icon, command: Command, name: &'static str) {
    let name = app.plain_name(name, crate::models::helps(command));
    let tip = format!("Task bar: {name}");
    ui.add_enabled_ui(command.enabled(app), |ui| {
        if icons::button(ui, icon, &tip, false, SIDE).clicked() {
            let ctx = ui.ctx().clone();
            app.run(&ctx, command);
        }
    });
}

fn row(app: &mut PhotogonApp, ui: &mut Ui, items: &[(Icon, Command, &'static str)]) {
    for &(icon, command, name) in items {
        button(app, ui, icon, command, name);
    }
}

/// A picture that opens a menu.
fn list(
    app: &mut PhotogonApp,
    ui: &mut Ui,
    (icon, name): (Icon, &str),
    items: fn(&mut PhotogonApp, &mut Ui),
) {
    let tip = format!("Task bar: {name}");
    let button = icons::button(ui, icon, &tip, false, SIDE);
    Popup::menu(&button).show(|ui| items(app, ui));
}

pub(super) fn show(app: &mut PhotogonApp, ui: &mut Ui, about: About) {
    use Command as C;
    let adjustments = (Icon::Adjust, "New adjustment layer");
    match about {
        About::Selection => {
            row(
                app,
                ui,
                &[
                    (
                        Icon::RefineEdge,
                        C::SelectAndMask,
                        "Select and Mask (basic)…",
                    ),
                    (Icon::Feather, C::Feather, "Feather…"),
                ],
            );
            list(app, ui, (Icon::SelAdd, "Modify selection"), |app, ui| {
                crate::menus::modify_selection(app, ui);
            });
            row(
                app,
                ui,
                &[
                    (Icon::Inverse, C::InvertSelection, "Inverse"),
                    (
                        Icon::Transform,
                        C::TransformSelectionHandles,
                        "Transform Selection",
                    ),
                ],
            );
            ui.separator();
            row(
                app,
                ui,
                &[
                    (
                        Icon::Mask,
                        C::MaskRevealSelection,
                        "Mask from the selection",
                    ),
                    (Icon::Duplicate, C::LayerViaCopy, "Layer via Copy"),
                ],
            );
            list(app, ui, adjustments, crate::menus::adjustment_layers);
            row(
                app,
                ui,
                &[
                    (Icon::Fill, C::FillForeground, "Fill with Foreground"),
                    (Icon::Trash, C::Clear, "Clear"),
                ],
            );
            ui.separator();
            row(app, ui, &[(Icon::Deselect, C::Deselect, "Deselect")]);
        }
        About::Mask => row(
            app,
            ui,
            &[
                (Icon::MaskInvert, C::MaskInvert, "Invert Mask"),
                (
                    Icon::RefineEdge,
                    C::SelectAndMask,
                    "Select and Mask (basic)…",
                ),
                (Icon::QuickMask, C::MaskOverlay, "Show Mask as Red Overlay"),
                (Icon::MaskOff, C::MaskToggle, "Disable or Enable Mask"),
                (Icon::MaskApply, C::MaskApply, "Apply Mask"),
                (Icon::Trash, C::MaskDelete, "Delete Mask"),
            ],
        ),
        About::Layer => {
            row(
                app,
                ui,
                &[
                    (Icon::Subject, C::SelectSubject, "Select Subject (basic)"),
                    (
                        Icon::CutOut,
                        C::RemoveBackground,
                        "Remove Background (basic)",
                    ),
                    (Icon::Transform, C::FreeTransform, "Free Transform"),
                ],
            );
            ui.separator();
            row(app, ui, &[(Icon::Mask, C::MaskRevealAll, "Add Mask")]);
            list(app, ui, adjustments, crate::menus::adjustment_layers);
            row(
                app,
                ui,
                &[(Icon::Smart, C::ConvertToSmart, "Convert to Smart Object")],
            );
        }
        About::Picture => {
            row(
                app,
                ui,
                &[
                    (Icon::Subject, C::SelectSubject, "Select Subject (basic)"),
                    (
                        Icon::CutOut,
                        C::RemoveBackground,
                        "Remove Background (basic)",
                    ),
                ],
            );
            ui.separator();
            list(app, ui, adjustments, crate::menus::adjustment_layers);
            let tip = "Task bar: Crop";
            if icons::button(ui, Icon::Crop, tip, false, SIDE).clicked() {
                app.tools.select(tools::Tool::Crop);
            }
            row(
                app,
                ui,
                &[(Icon::Duplicate, C::DuplicateLayer, "Duplicate Layer…")],
            );
        }
        About::Text => text(app, ui),
        About::Shape => shape_looks::show(app, ui, false),
        About::Crop => cropping(app, ui),
    }
}

/// Font, size, color and place, then Dynamic Text.
fn text(app: &mut PhotogonApp, ui: &mut Ui) {
    let fonts = app.fonts.clone();
    let measure = Measure::of(app);
    if let Some(shown) = text_format::shown(app) {
        let mut view = shown.view.clone();
        compact(ui, "task", &mut view, &fonts, measure);
        color_box(ui, "Task bar: text color", &mut view.color).on_hover_text("Text color");
        let change = Change::between(&shown.view, &view);
        if !change.is_empty() {
            change.remember(&mut app.tools.options);
            text_format::apply(app, shown.id, &change);
        }
        ui.separator();
    }
    dynamic_text::buttons(app, ui, SIDE);
}

fn cropping(app: &mut PhotogonApp, ui: &mut Ui) {
    crop_options::ratio_list(app, ui, "task-crop-ratio").on_hover_text("Ratio");
    let o = &mut app.tools.options.crop;
    let turned = icons::button(
        ui,
        Icon::Upright,
        "Task bar: Swap width and height",
        o.portrait,
        SIDE,
    );
    if turned.clicked() {
        o.portrait = !o.portrait;
        crop::refit(app);
    }
    if let Some(c) = &mut app.tools.crop {
        let tip = "Task bar: Straighten";
        if icons::button(ui, Icon::Straighten, tip, c.straighten, SIDE).clicked() {
            c.straighten = !c.straighten;
        }
    }
    ui.separator();
    if icons::button(ui, Icon::Forbid, "Task bar: Cancel crop", false, SIDE).clicked() {
        app.tools.crop = None;
    }
    if icons::button(ui, Icon::Tick, "Task bar: Apply crop", false, SIDE).clicked() {
        let ctx = ui.ctx().clone();
        crop::apply(app, &ctx);
    }
}
