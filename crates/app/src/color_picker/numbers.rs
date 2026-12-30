//! The number fields: each component in its space, the inks and the hex code.

use egui::{ComboBox, DragValue, Grid, TextEdit, Ui, WidgetInfo};
use photogon_core::color::{parse_hex, to_hex};

use super::shade::Axis;
use super::state::Open;
use super::typed;
use crate::theme;

/// Letter, full name and unit of each component.
const PARTS: [(Axis, &str, &str, &str); 9] = [
    (Axis::Hue, "H", "Hue", "°"),
    (Axis::Saturation, "S", "Saturation", "%"),
    (Axis::Brightness, "B", "Brightness", "%"),
    (Axis::Red, "R", "Red", ""),
    (Axis::Green, "G", "Green", ""),
    (Axis::Blue, "B", "Blue", ""),
    (Axis::Light, "L", "Lightness", ""),
    (Axis::LabA, "a", "Lab a", ""),
    (Axis::LabB, "b", "Lab b", ""),
];

const INKS: [(&str, &str); 4] = [
    ("C", "Cyan"),
    ("M", "Magenta"),
    ("Y", "Yellow"),
    ("K", "Black ink"),
];

/// A number box that a screen reader calls by its full name.
fn number(ui: &mut Ui, value: &mut f32, range: (f32, f32), unit: &str, name: &str) -> bool {
    let drag = DragValue::new(value)
        .range(range.0..=range.1)
        .speed(0.5)
        .max_decimals(0)
        .suffix(unit.to_owned());
    let response = ui.add_sized([58.0, theme::ROW], drag);
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_label(name));
    response.changed()
}

fn component(ui: &mut Ui, open: &mut Open, index: usize) {
    let (axis, letter, name, unit) = PARTS[index];
    let on = open.kept.axis == axis;
    let radio = ui.radio(on, letter);
    radio.widget_info(|| {
        let about = format!("{name} on the slider");
        WidgetInfo::selected(egui::Role::RadioButton, true, on, about)
    });
    if radio.clicked() {
        open.kept.axis = axis;
    }
    let mut value = open.shade.get(axis);
    if value.abs() < 0.5 {
        // Not "-0".
        value = 0.0;
    }
    if number(ui, &mut value, axis.range(), unit, name) {
        open.shade.put(axis, value);
        open.touch();
    }
}

fn ink(ui: &mut Ui, open: &mut Open, index: usize) {
    let (letter, name) = INKS[index];
    let Some(print) = open.print.clone() else {
        return;
    };
    let now = open.shade.color();
    let mut inks = match open.inks {
        Some((typed, made)) if made[..3] == now[..3] => typed,
        _ => match &open.press {
            Some(press) => typed::inks_of(press, now).map(|v| v * 100.0),
            None => print.inks(now),
        },
    };
    ui.label(letter);
    if number(ui, &mut inks[index], (0.0, 100.0), "%", name) {
        // A CMYK picture gets the inks as they are typed.
        open.take(match &open.press {
            Some(press) => typed::inks(press, inks.map(|v| (v / 100.0).clamp(0.0, 1.0))),
            None => print.from_inks(inks),
        });
        open.inks = Some((inks, open.shade.color()));
    }
}

/// HSB beside RGB, then the hex code, then the numbers chosen from a list.
pub fn show(ui: &mut Ui, open: &mut Open) {
    Grid::new("color-picker-numbers")
        .num_columns(4)
        .spacing([8.0, 6.0])
        .show(ui, |ui| {
            for row in 0..3 {
                component(ui, open, row);
                component(ui, open, 3 + row);
                ui.end_row();
            }
        });
    ui.add_space(4.0);
    ui.horizontal(|ui| hex(ui, open));
    ui.add_space(6.0);
    more(ui, open);
    if open.with_alpha {
        ui.horizontal(|ui| {
            ui.label("Opacity");
            let mut percent = f32::from(open.shade.alpha) / 255.0 * 100.0;
            if number(ui, &mut percent, (0.0, 100.0), "%", "Color opacity") {
                open.shade.alpha = (percent / 100.0 * 255.0).round() as u8;
                open.touch();
            }
        });
    }
}

/// The numbers a print or a measurement needs, one kind at a time.
fn more(ui: &mut Ui, open: &mut Open) {
    let lab = &mut open.kept.lab;
    let list = ComboBox::from_id_salt("color-picker-more")
        .width(74.0)
        .selected_text(if *lab { "Lab" } else { "CMYK" })
        .show_ui(ui, |ui| {
            ui.selectable_value(lab, false, "CMYK");
            ui.selectable_value(lab, true, "Lab");
        });
    open.listing = list.inner.is_some();
    list.response.on_hover_text("More numbers");
    let lab = open.kept.lab;
    Grid::new("color-picker-more-numbers")
        .num_columns(4)
        .spacing([8.0, 6.0])
        .show(ui, |ui| {
            for row in 0..2 {
                for i in [row * 2, row * 2 + 1] {
                    if !lab {
                        ink(ui, open, i);
                    } else if i < 3 {
                        component(ui, open, 6 + i);
                    }
                }
                ui.end_row();
            }
        });
}

fn hex(ui: &mut Ui, open: &mut Open) {
    let label = ui.label("#");
    let now = to_hex(open.shade.color())
        .trim_start_matches('#')
        .to_owned();
    let mut text = open.hex.clone().unwrap_or_else(|| now.clone());
    let edit = ui
        .add(
            TextEdit::singleline(&mut text)
                .margin(egui::Margin::symmetric(3, 2))
                .min_size(egui::vec2(62.0, 18.0))
                .desired_width(62.0)
                .clip_text(false),
        )
        .labelled_by(label.id);
    ui.ctx()
        .accesskit_node_builder(edit.id, |node| node.set_label("Hex code"));
    if edit.changed()
        && let Some(c) = parse_hex(&text)
    {
        open.take(c);
    }
    // What is being typed stays as typed until the box is left.
    open.hex = edit.has_focus().then_some(text);
}
