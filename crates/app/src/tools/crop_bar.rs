//! The Crop tool's options bar.

use egui::{Context, DragValue, Popup, PopupCloseBehavior, Ui};

use super::{crop, crop_guides, crop_options};
use crate::app::PhotogonApp;
use crate::icons::{self, Icon};

pub fn show(app: &mut PhotogonApp, ui: &mut Ui, ctx: &Context) {
    crop_options::ratio_controls(app, ui);
    let gear = icons::button(ui, Icon::Gear, "Crop Options", false, 24.0);
    Popup::menu(&gear)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            let o = &mut app.tools.options.crop;
            ui.checkbox(&mut o.classic, "Use Classic Mode")
                .on_hover_text(
                    "On: the box moves and turns over a still picture. Off: the picture moves \
                     and turns under a still box.",
                );
            let centre = egui::Checkbox::new(&mut o.auto_center, "Auto Center Preview");
            ui.add_enabled(!o.classic, centre)
                .on_hover_text("Brings the box to the middle of the window after each change");
        });
    let tip = "Overlay Options";
    let grid = icons::prim_button(ui, icons::GRID, tip, false, 24.0);
    Popup::menu(&grid)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| crop_guides::menu(ui, &mut app.tools.options.crop));
    let options = &mut app.tools.options;
    ui.checkbox(&mut options.crop_delete, "Delete cropped pixels");
    ui.checkbox(&mut options.crop.fill, "Fill new areas (basic)")
        .on_hover_text(
            "Basic: fills what the crop adds beyond the picture with texture from the \
             lowest pixel layer, the way Remove fills. Other layers stay transparent there.",
        );
    let Some(c) = &mut app.tools.crop else {
        return;
    };
    let label = ui.label("Angle");
    let mut degrees = c.angle.to_degrees();
    let drag = DragValue::new(&mut degrees)
        .range(-180.0..=180.0)
        .speed(0.1)
        .suffix("\u{b0}")
        .max_decimals(1);
    if ui.add(drag).labelled_by(label.id).changed() {
        c.angle = degrees.to_radians();
    }
    let level = icons::button(ui, Icon::Straighten, "Straighten", c.straighten, 26.0)
        .on_hover_text("Then drag along a line that should be level");
    if level.clicked() {
        c.straighten = !c.straighten;
    }
    let pixels = c.pixels();
    ui.label(format!("{} \u{d7} {} px", pixels.w, pixels.h));
    if icons::button(ui, Icon::Forbid, "Cancel (Esc)", false, 26.0).clicked() {
        app.tools.crop = None;
    }
    if icons::button(ui, Icon::Tick, "Apply (Enter)", false, 26.0).clicked() {
        crop::apply(app, ctx);
    }
    crate::widgets::hint(
        ui,
        if app.tools.options.crop.classic {
            "Ctrl-drag turns the box"
        } else {
            "Drag outside the box to turn"
        },
    );
}
