//! The sliders of the panels: a name, a rail and a number. A double-click on
//! the name puts it back.

use egui::{Align, Color32, Layout, Mesh, Rect, RichText, Sense, Ui, pos2, vec2};
use photogon_core::develop::KNOBS;

use crate::theme;
use crate::widgets::Slider;

const NAME: f32 = 88.0;

/// A strip of colors under a slider that says where it leads.
pub type Rail<'a> = Option<&'a [Color32]>;

pub const WARMTH: [Color32; 3] = [
    Color32::from_rgb(70, 130, 235),
    Color32::from_rgb(190, 190, 190),
    Color32::from_rgb(240, 200, 60),
];
pub const TINTS: [Color32; 3] = [
    Color32::from_rgb(70, 190, 80),
    Color32::from_rgb(190, 190, 190),
    Color32::from_rgb(225, 80, 215),
];

pub fn strip(ui: &Ui, rect: Rect, colors: &[Color32]) {
    let mut mesh = Mesh::default();
    let n = colors.len().max(2) - 1;
    for (i, c) in colors.iter().enumerate() {
        let x = egui::lerp(rect.x_range(), i as f32 / n as f32);
        mesh.colored_vertex(pos2(x, rect.min.y), *c);
        mesh.colored_vertex(pos2(x, rect.max.y), *c);
        if i > 0 {
            let k = 2 * i as u32;
            mesh.add_triangle(k - 2, k - 1, k);
            mesh.add_triangle(k - 1, k, k + 1);
        }
    }
    ui.painter().add(mesh);
}

/// Whether the value changed.
pub fn row(
    ui: &mut Ui,
    name: &str,
    value: &mut f32,
    (low, high): (f32, f32),
    start: f32,
    rail: Rail,
) -> bool {
    ui.horizontal(|ui| {
        let height = ui.spacing().interact_size.y;
        let left = Layout::left_to_right(Align::Center);
        let label = ui
            .allocate_ui_with_layout(vec2(NAME, height), left, |ui| {
                ui.set_min_width(NAME);
                let text = RichText::new(name).size(12.0);
                ui.add(egui::Label::new(text).sense(Sense::click()).truncate())
            })
            .inner
            .on_hover_text("Double-click to reset");
        ui.spacing_mut().slider_width = (ui.available_width() - 58.0).max(60.0);
        let fine = high - low <= 20.0;
        let mut slider = Slider::new(value, low..=high).max_decimals(if fine { 2 } else { 0 });
        if low > 0.0 && high / low > 20.0 {
            slider = slider.logarithmic(true);
        }
        let response = ui.add(slider).labelled_by(label.id);
        if let Some(colors) = rail {
            let r = response.rect;
            let line = Rect::from_min_max(
                pos2(r.min.x + 5.0, r.center().y + 7.0),
                pos2(
                    r.min.x + ui.spacing().slider_width - 5.0,
                    r.center().y + 9.0,
                ),
            );
            strip(ui, line, colors);
        }
        let mut changed = response.changed();
        if label.double_clicked() && *value != start {
            *value = start;
            changed = true;
        }
        changed
    })
    .inner
}

/// The slider for one of the shared settings.
pub fn knob(ui: &mut Ui, values: &mut photogon_core::develop::Knobs, i: usize) -> bool {
    use photogon_core::develop::knobs::{TEMPERATURE, TINT};
    let k = &KNOBS[i];
    let rail: Rail = match i {
        TEMPERATURE => Some(&WARMTH),
        TINT => Some(&TINTS),
        _ => None,
    };
    row(ui, k.name, &mut values.0[i], (k.low, k.high), 0.0, rail)
}

/// The name of a tool over its settings.
pub fn title(ui: &mut Ui, name: &str) {
    ui.add_space(2.0);
    ui.label(RichText::new(name).strong().size(14.0));
    ui.add_space(4.0);
}

/// A smaller heading inside a panel.
pub fn part(ui: &mut Ui, name: &str) {
    ui.add_space(3.0);
    ui.label(RichText::new(name).size(11.0).color(theme::text_dim()));
}
