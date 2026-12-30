//! What a noise gradient is rolled with: roughness, color model, limits.

use egui::{DragValue, Ui};
use photogon_core::fill::{ColorRamp, Noise, NoiseModel};

use crate::widgets::{ComboBox, Slider};

/// Solid or Noise. The stops of a gradient that becomes noise wait here until
/// it is solid again.
pub fn kind(ui: &mut Ui, ramp: &mut ColorRamp) {
    let key = ui.scope_id().with("solid-ramp");
    let was = ramp.noise.is_some();
    let mut now = was;
    ComboBox::from_label("Gradient Type")
        .selected_text(if was { "Noise" } else { "Solid" })
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut now, false, "Solid");
            ui.selectable_value(&mut now, true, "Noise")
                .on_hover_text("The same number gives other bands than in Photoshop.");
        });
    if now == was {
        return;
    }
    if now {
        let solid = std::mem::replace(ramp, ColorRamp::rolled(Noise::default()));
        ui.data_mut(|d| d.insert_temp(key, solid));
    } else {
        let kept: Option<ColorRamp> = ui.data(|d| d.get_temp(key));
        *ramp = kept.unwrap_or_default();
    }
}

pub fn rows(ui: &mut Ui, ramp: &mut ColorRamp) {
    let Some(before) = ramp.noise else {
        return;
    };
    let mut n = before;
    let slider = Slider::new(&mut n.roughness, 0.0..=100.0)
        .suffix("%")
        .max_decimals(0)
        .text("Roughness");
    ui.add(slider);
    ComboBox::from_label("Color Model")
        .selected_text(
            NoiseModel::ALL
                .iter()
                .find(|m| m.0 == n.model)
                .map_or("", |m| m.1),
        )
        .show_ui(ui, |ui| {
            for (model, name) in NoiseModel::ALL {
                ui.selectable_value(&mut n.model, model, name);
            }
        });
    let parts = n.model.parts().into_iter().chain(["Opacity"]);
    egui::Grid::new("noise-limits").show(ui, |ui| {
        for (k, name) in parts.enumerate() {
            if k == 3 && !n.transparency {
                break;
            }
            ui.label(name);
            limit(ui, &format!("{name} from"), &mut n.min[k]);
            limit(ui, &format!("{name} to"), &mut n.max[k]);
            ui.end_row();
        }
    });
    ui.checkbox(&mut n.restrict, "Restrict Colors")
        .on_hover_text("No colors that are more vivid than print can show");
    ui.checkbox(&mut n.transparency, "Add Transparency");
    if ui.button("Randomize").clicked() {
        n.seed = n.seed.wrapping_mul(1_103_515_245).wrapping_add(12345) & 0x7FFF_FFFF;
    }
    if n != before {
        *ramp = ColorRamp::rolled(n);
    }
}

fn limit(ui: &mut Ui, name: &str, value: &mut f32) {
    let mut shown = *value * 100.0;
    let drag = DragValue::new(&mut shown)
        .range(0.0..=100.0)
        .suffix("%")
        .max_decimals(0);
    let response = ui.add(drag);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, name));
    if response.changed() {
        *value = shown / 100.0;
    }
}
