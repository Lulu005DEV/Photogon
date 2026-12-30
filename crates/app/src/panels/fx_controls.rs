//! The dialog controls of a table-driven filter, built from its settings
//! entry: one slider, box or list per setting, and a grid for a matrix.

use crate::widgets::Slider;
use egui::{DragValue, Grid, Ui};
use photogon_core::filter::fx::{Ctl, Fx, Param};

use crate::color_picker::unit_box;

/// One setting that is not part of a matrix.
fn single(ui: &mut Ui, value: &mut f32, p: &Param) {
    match p.ctl {
        Ctl::Float(lo, hi) => {
            ui.add(Slider::new(value, lo..=hi).text(p.label));
        }
        Ctl::Log(lo, hi) => {
            ui.add(Slider::new(value, lo..=hi).logarithmic(true).text(p.label));
        }
        Ctl::Angle => {
            ui.add(Slider::new(value, -180.0..=180.0).text(p.label));
        }
        Ctl::Int(lo, hi) => {
            let mut n = *value as i32;
            ui.add(Slider::new(&mut n, lo..=hi).text(p.label));
            *value = n as f32;
        }
        Ctl::Check => {
            let mut on = *value >= 0.5;
            ui.checkbox(&mut on, p.label);
            *value = f32::from(on);
        }
        Ctl::Choice(names) => {
            let at = (*value as usize).min(names.len().saturating_sub(1));
            crate::widgets::ComboBox::from_label(p.label)
                .selected_text(names[at])
                .show_ui(ui, |ui| {
                    for (i, name) in names.iter().enumerate() {
                        ui.selectable_value(value, i as f32, *name);
                    }
                });
        }
        Ctl::Seed => {
            ui.horizontal(|ui| {
                ui.add(DragValue::new(value).range(0.0..=99_999.0).speed(1.0));
                if ui.button("New seed").clicked() {
                    *value = (*value + 7919.0) % 100_000.0;
                }
                ui.label(p.label);
            });
        }
        Ctl::Cell(..) | Ctl::Rgb(_) => {}
    }
}

/// A run of matrix cells, five to a row.
fn matrix(ui: &mut Ui, id: usize, cells: &mut [f32], p: &Param) {
    let Ctl::Cell(lo, hi) = p.ctl else {
        return;
    };
    Grid::new(("fx-matrix", id)).show(ui, |ui| {
        for (i, v) in cells.iter_mut().enumerate() {
            let mut n = *v as i32;
            ui.add(DragValue::new(&mut n).range(lo..=hi).speed(0.1));
            *v = n as f32;
            if i % 5 == 4 {
                ui.end_row();
            }
        }
    });
}

fn is_cell(p: &Param) -> bool {
    matches!(p.ctl, Ctl::Cell(..))
}

/// Draws every setting; true when one changed.
pub fn controls(ui: &mut Ui, fx: &mut Fx) -> bool {
    let before = *fx;
    let spec = fx.spec();
    if spec.basic {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            "Basic version: reduced compared with Photoshop's.",
        );
    }
    if !spec.tip.is_empty() {
        ui.add(egui::Label::new(egui::RichText::new(spec.tip).weak()).wrap());
    }
    let mut i = 0;
    while i < spec.params.len() {
        let p = &spec.params[i];
        if p.ctl == Ctl::Rgb(0) {
            if let Some(slots) = fx.values.get_mut(i..i + 3) {
                let mut rgb = [slots[0], slots[1], slots[2]];
                ui.horizontal(|ui| {
                    ui.label(p.label);
                    unit_box(ui, p.label, &mut rgb);
                });
                slots.copy_from_slice(&rgb);
            }
            i += 3;
        } else if is_cell(p) {
            let run = spec.params[i..].iter().take_while(|q| is_cell(q)).count();
            ui.label(p.label);
            matrix(ui, i, &mut fx.values[i..i + run], p);
            i += run;
        } else {
            single(ui, &mut fx.values[i], p);
            i += 1;
        }
    }
    *fx = fx.clamped();
    *fx != before
}
