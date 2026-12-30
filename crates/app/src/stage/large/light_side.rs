//! The settings of Lighting Effects.

use egui::Ui;
use photogon_core::filter::window::{Large, Light, LightKind, Lights, Texture};

use super::blur_side::percent;
use super::maps::choose;
use super::{Source, Work, light_pins};
use crate::color_picker::unit_box;
use crate::icons::{self, Icon};
use crate::widgets::{ComboBox, Slider};

fn color(ui: &mut Ui, name: &str, c: &mut [f32; 3]) {
    ui.horizontal(|ui| {
        ui.label(name);
        unit_box(ui, name, c);
    });
}

fn both(ui: &mut Ui, name: &str, v: &mut f32) {
    let mut p = *v * 100.0;
    let slider = Slider::new(&mut p, -100.0..=100.0).max_decimals(0);
    ui.add(slider.text(name));
    *v = p / 100.0;
}

pub(super) fn show(ui: &mut Ui, w: &mut Work) {
    let size = (w.doc.width as f32, w.doc.height as f32);
    let near = size.0.min(size.1);
    let Large::Lighting(l) = &mut w.large else {
        return;
    };
    let pick = &mut w.light.pick;
    ui.horizontal(|ui| {
        ui.strong("Lights");
        for (kind, name) in LightKind::ALL {
            let tip = format!("Adds a light of the kind {name}");
            let add = ui.button(format!("+ {name}")).on_hover_text(tip);
            if add.clicked() && l.lights.len() < 16 {
                let shift = l.lights.len() as f32 * near * 0.08;
                let mut light = Light {
                    kind,
                    ..light_pins::first(size)
                };
                light.at.0 += shift;
                light.aim.0 += shift;
                l.lights.push(light);
                *pick = l.lights.len() - 1;
            }
        }
    });
    list(ui, l, pick);
    ui.separator();
    if let Some(light) = l.lights.get_mut(*pick) {
        ui.strong("This Light");
        let now = LightKind::ALL.iter().find(|k| k.0 == light.kind);
        ComboBox::from_label("Kind")
            .selected_text(now.map_or("", |k| k.1))
            .show_ui(ui, |ui| {
                for (kind, name) in LightKind::ALL {
                    ui.selectable_value(&mut light.kind, kind, name);
                }
            });
        color(ui, "Color", &mut light.color);
        both(ui, "Intensity", &mut light.intensity);
        if light.kind == LightKind::Spot {
            percent(ui, "Hotspot", &mut light.hotspot);
        }
        let height = Slider::new(&mut light.height, 1.0..=near * 3.0);
        ui.add(height.max_decimals(0).suffix(" px").text("Height"))
            .on_hover_text("How far above the picture the lamp hangs");
    }
    ui.separator();
    ui.strong("Picture");
    color(ui, "Color of the Shadows", &mut l.ambient_color);
    percent(ui, "Ambience", &mut l.ambience);
    let exposure = Slider::new(&mut l.exposure, -3.0..=3.0).max_decimals(2);
    ui.add(exposure.text("Exposure"));
    percent(ui, "Gloss", &mut l.gloss);
    percent(ui, "Metallic", &mut l.metallic);
    ui.separator();
    ui.strong("Texture");
    texture(ui, l, &mut w.source, &w.doc, w.layer);
    ui.add_enabled_ui(l.texture != Texture::None, |ui| {
        percent(ui, "Bump Height", &mut l.height);
    });
}

fn list(ui: &mut Ui, l: &mut Lights, pick: &mut usize) {
    let many = l.lights.len() > 1;
    let mut gone = None;
    for (i, light) in l.lights.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            let eye = if light.on { Icon::Eye } else { Icon::EyeOff };
            let tip = format!("Light {} on or off", i + 1);
            if icons::button(ui, eye, &tip, false, 22.0).clicked() {
                light.on = !light.on;
            }
            let name = LightKind::ALL.iter().find(|k| k.0 == light.kind);
            let name = format!("{} {}", name.map_or("", |k| k.1), i + 1);
            if ui.selectable_label(*pick == i, name).clicked() {
                *pick = i;
            }
            let tip = format!("Delete light {}", i + 1);
            if many && icons::button(ui, Icon::Trash, &tip, false, 22.0).clicked() {
                gone = Some(i);
            }
        });
    }
    if let Some(i) = gone {
        l.lights.remove(i);
        *pick = pick.saturating_sub(usize::from(*pick >= i));
    }
}

fn texture(
    ui: &mut Ui,
    l: &mut Lights,
    source: &mut Source,
    doc: &photogon_core::Document,
    layer: photogon_core::LayerId,
) {
    let own = [
        (Texture::Gray, "Brightness"),
        (Texture::Red, "Red"),
        (Texture::Green, "Green"),
        (Texture::Blue, "Blue"),
    ];
    ui.horizontal_wrapped(|ui| {
        ui.label("Of the picture:");
        for (t, name) in own {
            if ui.selectable_label(l.texture == t, name).clicked() {
                l.texture = t;
                *source = Source::None;
            }
        }
    });
    if choose(ui, "From a channel", source, doc, layer) {
        l.texture = source.sheet(doc, layer).map_or(Texture::None, Texture::Map);
    }
    if l.texture != Texture::None && ui.button("No Texture").clicked() {
        l.texture = Texture::None;
        *source = Source::None;
    }
}
