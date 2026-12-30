//! Properties of the active shape layer: size and place, corners, fill and
//! stroke. Changing them keeps the shape live.

use egui::{DragValue, Id, Ui};
use photogon_core::doc::{ShapeKind, ShapeSpec};
use photogon_core::vector::live;

use crate::icons::{self, Icon};

fn number(ui: &mut Ui, name: &str, value: &mut f64, suffix: &str) -> bool {
    let label = ui.label(name);
    let drag = DragValue::new(value).max_decimals(1).suffix(suffix);
    let drag = drag.update_while_editing(false);
    ui.add_sized([72.0, 20.0], drag)
        .labelled_by(label.id)
        .changed()
}

/// W, H, X, Y and the angle, in canvas pixels.
fn transform(ui: &mut Ui, spec: &mut ShapeSpec, offset: (i32, i32)) {
    let Some(now) = live::numbers(spec) else {
        return;
    };
    let mut n = now;
    let key = Id::NULL.with("shape-properties-link");
    let mut link: bool = ui.data(|d| d.get_temp(key)).unwrap_or(false);
    ui.weak("Transform");
    egui::Grid::new("shape-numbers")
        .num_columns(5)
        .min_col_width(8.0)
        .spacing([6.0, 4.0])
        .show(ui, |ui| {
            let (dx, dy) = (f64::from(offset.0), f64::from(offset.1));
            if number(ui, "W", &mut n.w, " px") {
                n.w = n.w.max(1.0);
                if link && now.w > 0.0 {
                    n.h = now.h * n.w / now.w;
                }
            }
            let tip = "Link width and height";
            if icons::button(ui, Icon::Link, tip, link, 20.0).clicked() {
                link = !link;
            }
            let mut x = n.x + dx;
            if number(ui, "X", &mut x, " px") {
                n.x = x - dx;
            }
            ui.end_row();
            if number(ui, "H", &mut n.h, " px") {
                n.h = n.h.max(1.0);
                if link && now.h > 0.0 {
                    n.w = now.w * n.h / now.h;
                }
            }
            ui.label("");
            let mut y = n.y + dy;
            if number(ui, "Y", &mut y, " px") {
                n.y = y - dy;
            }
            ui.end_row();
            number(ui, "Angle", &mut n.angle, "°");
        });
    ui.data_mut(|d| d.insert_temp(key, link));
    if n != now {
        live::set_numbers(spec, n);
    }
}

fn corner(ui: &mut Ui, r: &mut [f32; 4], i: usize, tip: &str, touched: &mut Option<usize>) {
    let drag = DragValue::new(&mut r[i])
        .range(0.0..=5000.0)
        .suffix(" px")
        .speed(0.5);
    let response = ui.add_sized([72.0, 20.0], drag);
    let value = f64::from(r[i]);
    let tip = format!("{tip} corner radius");
    if super::named::number(response, &tip, value).changed() {
        *touched = Some(i);
    }
}

/// The corner radii: four for a rectangle, linked or not, one otherwise.
fn corners(ui: &mut Ui, kind: &mut ShapeKind) {
    let Some(old) = live::radii(kind) else {
        return;
    };
    let mut r = old;
    let four = matches!(
        kind,
        ShapeKind::Rectangle { .. } | ShapeKind::RoundedRect { .. }
    );
    if !four {
        let drag = DragValue::new(&mut r[0]).range(0.0..=5000.0);
        ui.add(drag.prefix("Corner radius ").suffix(" px"));
        if r != old {
            live::set_radii(kind, [r[0]; 4]);
        }
        return;
    }
    let key = Id::NULL.with("corner-link");
    let same = old.iter().all(|&v| v == old[0]);
    let mut link: bool = ui.data(|d| d.get_temp(key)).unwrap_or(same) && same;
    ui.weak("Corner radius");
    let mut touched = None;
    egui::Grid::new("corners").num_columns(3).show(ui, |ui| {
        corner(ui, &mut r, 0, "Top left", &mut touched);
        let tip = "Link the corner radii";
        if icons::button(ui, Icon::Link, tip, link, 20.0).clicked() {
            link = !link;
            if link {
                // Linking makes all four like the first.
                touched = Some(0);
            }
        }
        corner(ui, &mut r, 1, "Top right", &mut touched);
        ui.end_row();
        corner(ui, &mut r, 3, "Bottom left", &mut touched);
        ui.label("");
        corner(ui, &mut r, 2, "Bottom right", &mut touched);
    });
    if link && let Some(i) = touched {
        r = [r[i]; 4];
    }
    ui.data_mut(|d| d.insert_temp(key, link));
    if r != old {
        live::set_radii(kind, r);
    }
}

fn kind_controls(ui: &mut Ui, spec: &mut ShapeSpec) {
    corners(ui, &mut spec.kind);
    match &mut spec.kind {
        ShapeKind::Polygon { sides, .. } => {
            ui.add(DragValue::new(sides).range(3..=100).prefix("Sides "));
        }
        ShapeKind::Star {
            points,
            ratio,
            smooth,
            ..
        } => {
            ui.add(DragValue::new(points).range(3..=100).prefix("Points "));
            let mut percent = *ratio * 100.0;
            let drag = DragValue::new(&mut percent).range(5.0..=99.0);
            if ui.add(drag.suffix("%").prefix("Star Ratio ")).changed() {
                *ratio = percent / 100.0;
            }
            ui.checkbox(smooth, "Smooth Star Indents");
        }
        ShapeKind::Combined { parts } => {
            ui.weak(format!("{} parts combined", parts.len()));
        }
        _ => {}
    }
}

/// Edits `spec` in place; true if anything changed. Its fill and stroke are
/// drawn by the caller, with the same controls as the options bar.
pub fn controls(ui: &mut Ui, spec: &mut ShapeSpec, offset: (i32, i32)) -> bool {
    let before = spec.clone();
    transform(ui, spec, offset);
    kind_controls(ui, spec);
    *spec != before
}
