//! The options bar while transforming.

use egui::{DragValue, Ui, vec2};

use super::bar_parts::{method, modes, pivot_grid};
use super::geometry::MOST_SKEW;
use super::{Mode, Params, apply, cancel, refresh};
use crate::app::PhotogonApp;
use crate::icons::{self, Icon};

fn number(ui: &mut Ui, label: &str, value: &mut f32, suffix: &str) -> bool {
    let text = ui.label(label);
    let drag = DragValue::new(value).suffix(suffix).max_decimals(2);
    ui.add(drag).labelled_by(text.id).changed()
}

fn skew(ui: &mut Ui, label: &str, name: &str, value: &mut f32) -> bool {
    let text = ui.label(label).on_hover_text(name);
    let drag = DragValue::new(value)
        .range(-MOST_SKEW..=MOST_SKEW)
        .suffix("°")
        .max_decimals(2)
        .speed(0.5);
    let response = ui.add(drag).labelled_by(text.id).on_hover_text(name);
    response.changed()
}

fn free_numbers(app: &mut PhotogonApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let Some(s) = &mut app.transform else {
        return;
    };
    let o = &mut app.tools.options.transform;
    let p = s.params;
    let mut spot = s.pivot_point();
    let mut size = p.scale * 100.0;
    let mut degrees = p.angle.to_degrees();
    let mut lean = vec2(p.skew.x.to_degrees(), p.skew.y.to_degrees());
    let mut changed = number(ui, "X", &mut spot.x, " px");
    changed |= number(ui, "Y", &mut spot.y, " px");
    let wide = number(ui, "W", &mut size.x, "%");
    let tip = "Link width and height";
    if icons::button(ui, Icon::Link, tip, o.link, 22.0).clicked() {
        o.link = !o.link;
    }
    let tall = number(ui, "H", &mut size.y, "%");
    changed |= wide || tall;
    if o.link {
        // The other side keeps its share.
        if wide && p.scale.x != 0.0 {
            size.y = p.scale.y * size.x / p.scale.x;
        } else if tall && p.scale.y != 0.0 {
            size.x = p.scale.x * size.y / p.scale.y;
        }
    }
    if s.carve.is_none() {
        changed |= number(ui, "Angle", &mut degrees, "°");
        ui.label("Skew");
        changed |= skew(ui, "H:", "Horizontal skew", &mut lean.x);
        changed |= skew(ui, "V:", "Vertical skew", &mut lean.y);
    }
    if changed {
        // X and Y place the reference point; everything else keeps it.
        let keep = |v: f32| if v.abs() < 0.01 { 0.01 } else { v };
        let next = Params {
            scale: vec2(keep(size.x / 100.0), keep(size.y / 100.0)),
            angle: degrees.to_radians(),
            skew: vec2(lean.x.to_radians(), lean.y.to_radians()),
            ..p
        };
        s.params = s.pinned(next, spot);
        refresh(app, &ctx);
    }
}

fn extras(app: &mut PhotogonApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let Some(s) = &mut app.transform else {
        return;
    };
    match s.mode {
        Mode::Warp => super::warp::bar(app, ui),
        Mode::Puppet => {
            ui.label(format!("{} pins", s.pins.len()));
            let remove = ui.add_enabled(s.pin.is_some(), egui::Button::new("Remove pin"));
            if remove.clicked() && s.remove_pin() {
                refresh(app, &ctx);
            }
        }
        Mode::PerspectiveWarp => super::planes_bar::bar(app, ui),
        _ => {}
    }
}

/// Goes to Warp, or back to Free Transform with the warp kept.
fn warp_toggle(app: &mut PhotogonApp, ui: &mut Ui) {
    let Some(s) = &mut app.transform else {
        return;
    };
    if matches!(s.mode, Mode::Puppet | Mode::PerspectiveWarp) {
        return;
    }
    let warping = s.mode == Mode::Warp;
    let tip = "Switch between Free Transform and Warp";
    if icons::button(ui, Icon::WarpGrid, tip, warping, 26.0).clicked() {
        s.change_mode(if warping { Mode::Free } else { Mode::Warp });
        let ctx = ui.ctx().clone();
        refresh(app, &ctx);
    }
}

pub fn bar(app: &mut PhotogonApp, ui: &mut Ui) {
    let Some(s) = &app.transform else {
        return;
    };
    let carving = s.carve.is_some();
    if carving {
        ui.colored_label(crate::theme::accent(), "Content-Aware Scale");
    } else {
        ui.colored_label(crate::theme::accent(), "Transform");
        modes(app, ui);
    }
    ui.separator();
    if app.transform.as_ref().is_some_and(|s| s.mode == Mode::Free) {
        pivot_grid(app, ui);
        free_numbers(app, ui);
    }
    if carving {
        super::carve::bar(app, ui);
        return;
    }
    extras(app, ui);
    if let Some(s) = &mut app.transform {
        method(ui, &mut s.method);
    }
    warp_toggle(app, ui);
}

/// Cancel and apply, at the right end of the bar. Laid out right to left.
pub fn finish_buttons(app: &mut PhotogonApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    if icons::button(ui, Icon::Tick, "Apply (Enter)", false, 26.0).clicked() {
        apply(app, &ctx);
    }
    if icons::button(ui, Icon::Forbid, "Cancel (Esc)", false, 26.0).clicked() {
        cancel(app);
    }
}
