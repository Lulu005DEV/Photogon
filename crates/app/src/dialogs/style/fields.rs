//! The rows of the style window's pages: a name on the right edge of a
//! column, and its control beside it.

use crate::widgets::Slider;
use egui::{Align, Layout, Response, Sense, Stroke, Ui, vec2};
use photogon_core::blend::BlendMode;
use photogon_core::color::Rgba8;
use photogon_core::doc::{Contour, Light};

use super::{contour_edit, widgets};
use crate::color_picker::color_box;
use crate::theme;

const NAMES: f32 = 96.0;

/// A heading over the rows that follow.
pub fn group(ui: &mut Ui, name: &str) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.strong(name);
        let y = ui.max_rect().center().y;
        let x = ui.cursor().left()..=ui.max_rect().right() - 4.0;
        ui.painter().hline(x, y, Stroke::new(1.0, theme::border()));
    });
    ui.add_space(2.0);
}

/// One named row.
pub fn row(ui: &mut Ui, name: &str, add: impl FnOnce(&mut Ui) -> Response) -> Response {
    ui.horizontal(|ui| {
        let height = ui.spacing().interact_size.y;
        let side = Layout::right_to_left(Align::Center);
        let label = ui.allocate_ui_with_layout(vec2(NAMES, height), side, |ui| {
            ui.set_min_width(NAMES);
            ui.label(name)
        });
        add(ui).labelled_by(label.inner.id)
    })
    .inner
}

/// A row without a name of its own.
pub fn under(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.add_space(NAMES + ui.spacing().item_spacing.x);
        add(ui);
    });
}

fn slide(ui: &mut Ui, name: &str, v: &mut f32, max: f32, unit: &str, log: bool) -> Response {
    row(ui, name, |ui| {
        ui.spacing_mut().slider_width = 150.0;
        ui.add(
            Slider::new(v, 0.0..=max)
                .clamping(egui::SliderClamping::Edits)
                .logarithmic(log)
                .smallest_positive(1.0)
                .max_decimals(0)
                .suffix(unit),
        )
    })
}

/// A length in pixels.
pub fn pixels(ui: &mut Ui, name: &str, value: &mut f32, max: f32) {
    slide(ui, name, value, max, " px", true);
}

/// A value that is a percentage already.
pub fn amount(ui: &mut Ui, name: &str, value: &mut f32, max: f32) {
    slide(ui, name, value, max, " %", false);
}

/// A 0 to 1 amount shown as a percentage.
pub fn percent(ui: &mut Ui, name: &str, value: &mut f32) {
    let mut shown = (*value * 100.0).round();
    // Only a real change writes back, so rounding never counts as an edit.
    if slide(ui, name, &mut shown, 100.0, " %", false).changed() {
        *value = shown / 100.0;
    }
}

/// The blend mode, with the color beside it if there is one.
pub fn blend(ui: &mut Ui, name: &str, mode: &mut BlendMode, color: Option<(&str, &mut Rgba8)>) {
    row(ui, name, |ui| {
        let menu = egui::ComboBox::from_id_salt(name)
            .selected_text(mode.label())
            .width(140.0)
            .height(460.0)
            .show_ui(ui, |ui| {
                crate::widgets::blend_modes(ui, mode, false);
            })
            .response;
        if let Some((name, color)) = color {
            color_box(ui, name, color).on_hover_text(name);
        }
        menu
    });
}

/// A list of named choices.
pub fn choice<T: PartialEq + Copy>(ui: &mut Ui, name: &str, value: &mut T, all: &[(T, &str)]) {
    let now = all.iter().find(|a| a.0 == *value).map_or("", |a| a.1);
    row(ui, name, |ui| {
        egui::ComboBox::from_id_salt(name)
            .selected_text(now)
            .width(140.0)
            .show_ui(ui, |ui| {
                for (v, label) in all {
                    ui.selectable_value(value, *v, *label);
                }
            })
            .response
    });
}

/// The dial: a hand points where the light comes from. With `altitude`, the
/// point is also nearer the middle the higher the light stands.
fn dial(ui: &mut Ui, angle: &mut f32, altitude: Option<&mut f32>) -> bool {
    let (area, response) = ui.allocate_exact_size(vec2(44.0, 44.0), Sense::click_and_drag());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, "Light direction"));
    let (middle, radius) = (area.center(), 20.0);
    let line = Stroke::new(1.0, theme::text_dim());
    ui.painter().circle(middle, radius, theme::surround(), line);
    let mut changed = false;
    let high = altitude.as_ref().map(|a| **a);
    if let Some(p) = response.interact_pointer_pos() {
        let v = p - middle;
        if v.length() > 1.0 {
            *angle = (-v.y).atan2(v.x).to_degrees().round();
        }
        if let Some(a) = altitude {
            *a = ((1.0 - (v.length() / radius).min(1.0)) * 90.0).round();
        }
        changed = true;
    }
    let reach = radius * high.map_or(1.0, |a| 1.0 - a.clamp(0.0, 90.0) / 90.0);
    let (sin, cos) = angle.to_radians().sin_cos();
    let to = middle + vec2(cos, -sin) * reach;
    let hand = Stroke::new(1.5, theme::accent());
    if high.is_none() {
        ui.painter().line_segment([middle, to], hand);
    } else {
        ui.painter().circle_filled(to, 3.0, theme::accent());
    }
    changed
}

/// The light an effect uses: its own, or the one all effects share, which
/// then changes for all of them.
pub fn light(
    ui: &mut Ui,
    angle: &mut f32,
    altitude: Option<&mut f32>,
    global: &mut bool,
    shared: &mut Light,
) {
    let (angle, altitude) = if *global {
        let high = altitude.is_some().then_some(&mut shared.altitude);
        (&mut shared.angle, high)
    } else {
        (angle, altitude)
    };
    let mut altitude = altitude;
    row(ui, "Angle", |ui| {
        dial(ui, angle, altitude.as_deref_mut());
        let mut response = None;
        ui.vertical(|ui| {
            let field = egui::DragValue::new(angle)
                .range(-180.0..=180.0)
                .max_decimals(0)
                .suffix("°");
            response = Some(ui.add(field));
            ui.checkbox(global, "Use Global Light")
                .on_hover_text("One light for every effect that has this tick");
        });
        response.unwrap_or_else(|| ui.label(""))
    });
    if let Some(a) = altitude {
        row(ui, "Altitude", |ui| {
            let field = egui::DragValue::new(a).range(0.0..=90.0).max_decimals(0);
            ui.add(field.suffix("°"))
        });
    }
}

/// The contour's shape, its menu, and whether its jumps are smoothed.
pub fn contour(ui: &mut Ui, name: &str, value: &mut Contour, smooth: &mut bool) {
    row(ui, name, |ui| {
        let (area, picture) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
        contour_edit::draw(ui, area, value, 1.2);
        let label = format!("Edit {name}");
        picture.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
        egui::Popup::from_toggle_button_response(&picture)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| contour_edit::show(ui, name, value));
        picture.on_hover_text("Click to edit the contour");
        let menu = widgets::contour_menu(ui, name, value);
        ui.checkbox(smooth, "Anti-aliased");
        menu
    });
}
