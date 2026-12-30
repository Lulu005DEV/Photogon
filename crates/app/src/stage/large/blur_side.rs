//! The settings of Blur Gallery.

use egui::{CollapsingHeader, Ui};
use photogon_core::filter::window::{Blurs, Grain, Large};

use super::Work;
use super::blur_pins::{Kind, Pin, added};
use crate::widgets::{ComboBox, Slider};

const KINDS: [(Kind, &str); 5] = [
    (Kind::Field, "Field Blur"),
    (Kind::Iris, "Iris Blur"),
    (Kind::Tilt, "Tilt-Shift"),
    (Kind::Path, "Path Blur"),
    (Kind::Spin, "Spin Blur"),
];

fn pixels(ui: &mut Ui, name: &str, v: &mut f32, most: f32) {
    let slider = Slider::new(v, 0.0..=most).logarithmic(true);
    ui.add(slider.max_decimals(0).suffix(" px").text(name));
}

/// A number from 0 to 1 as percent.
pub(super) fn percent(ui: &mut Ui, name: &str, v: &mut f32) {
    let mut p = *v * 100.0;
    ui.add(
        Slider::new(&mut p, 0.0..=100.0)
            .max_decimals(0)
            .suffix("%")
            .text(name),
    );
    *v = p / 100.0;
}

fn degrees(ui: &mut Ui, name: &str, v: &mut f32, low: f32, high: f32) {
    let mut d = v.to_degrees();
    let slider = Slider::new(&mut d, low..=high).max_decimals(0);
    ui.add(slider.suffix("°").text(name));
    *v = d.to_radians();
}

fn used(b: &mut Blurs, kind: Kind) -> &mut bool {
    match kind {
        Kind::Field => &mut b.used.field,
        Kind::Iris => &mut b.used.iris,
        Kind::Tilt => &mut b.used.tilt,
        Kind::Path => &mut b.used.path,
        Kind::Spin => &mut b.used.spin,
    }
}

pub(super) fn show(ui: &mut Ui, w: &mut Work) {
    let state = &mut w.blur;
    let Large::BlurGallery(b) = &mut w.large else {
        return;
    };
    let size = (w.doc.width as f32, w.doc.height as f32);
    for (kind, name) in KINDS {
        let count = match kind {
            Kind::Field => b.fields.len(),
            Kind::Iris => b.irises.len(),
            Kind::Tilt => b.tilts.len(),
            Kind::Path => b.paths.len(),
            Kind::Spin => b.spins.len(),
        };
        ui.horizontal(|ui| {
            // Without a pin nothing is blurred this way.
            let mut on = *used(b, kind) && count > 0;
            let tick = ui.checkbox(&mut on, "");
            if tick.changed() {
                *used(b, kind) = on;
                state.kind = kind;
                if on && count == 0 {
                    let middle = egui::pos2(size.0 / 2.0, size.1 / 2.0);
                    state.pick = Some(added(b, kind, middle, size));
                }
            }
            let label = format!("Use {name}");
            tick.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, &label));
            let text = match count {
                0 => name.to_owned(),
                n => format!("{name} ({n})"),
            };
            let row = ui.selectable_label(state.kind == kind, text);
            let tip = "A click on the picture adds a pin of this kind";
            if row.on_hover_text(tip).clicked() {
                state.kind = kind;
                let last = count.checked_sub(1);
                state.pick = last.map(|at| Pin { kind, at });
            }
        });
        if state.kind == kind {
            ui.indent(name, |ui| match state.pick.filter(|p| p.kind == kind) {
                Some(pin) => settings(ui, b, pin),
                None => {
                    ui.weak("Click the picture to add a pin.");
                }
            });
        }
    }
    ui.separator();
    effects(ui, b);
}

fn settings(ui: &mut Ui, b: &mut Blurs, pin: Pin) {
    let i = pin.at;
    match pin.kind {
        Kind::Field => {
            if let Some(f) = b.fields.get_mut(i) {
                pixels(ui, "Blur", &mut f.blur, 500.0);
            }
        }
        Kind::Iris => {
            if let Some(iris) = b.irises.get_mut(i) {
                pixels(ui, "Blur", &mut iris.blur, 500.0);
                percent(ui, "Roundness", &mut iris.square);
                percent(ui, "Sharp Part", &mut iris.inner);
            }
        }
        Kind::Tilt => {
            if let Some(t) = b.tilts.get_mut(i) {
                pixels(ui, "Blur", &mut t.blur, 500.0);
                degrees(ui, "Angle", &mut t.angle, -180.0, 180.0);
            }
        }
        Kind::Path => {
            let Some(t) = b.paths.get_mut(i) else {
                return;
            };
            let mut both = t.speed.0.max(t.speed.1);
            let was = both;
            pixels(ui, "Speed", &mut both, 500.0);
            if both != was {
                let by = if was > 0.0 { both / was } else { 0.0 };
                t.speed = if was > 0.0 {
                    (t.speed.0 * by, t.speed.1 * by)
                } else {
                    (both, both)
                };
            }
            pixels(ui, "Start Point Speed", &mut t.speed.0, 500.0);
            pixels(ui, "End Point Speed", &mut t.speed.1, 500.0);
            percent(ui, "Taper", &mut t.taper);
            ui.checkbox(&mut t.centered, "Centered Blur")
                .on_hover_text("The trail lies on both sides of things instead of behind them");
        }
        Kind::Spin => {
            if let Some(s) = b.spins.get_mut(i) {
                degrees(ui, "Blur Angle", &mut s.turn, 0.0, 360.0);
                percent(ui, "Full Part", &mut s.inner);
            }
        }
    }
}

fn effects(ui: &mut Ui, b: &mut Blurs) {
    CollapsingHeader::new("Effects")
        .default_open(true)
        .show(ui, |ui| {
            ui.weak("Of Field Blur, Iris Blur and Tilt-Shift");
            percent(ui, "Light Bokeh", &mut b.bokeh.light);
            percent(ui, "Bokeh Color", &mut b.bokeh.color);
            let (low, high) = &mut b.bokeh.range;
            let whole = |v, from, to| Slider::new(v, from..=to).max_decimals(0);
            let top = *high;
            ui.add(whole(low, 0.0, 254.0).text("Light Range From"));
            ui.add(whole(high, 1.0, 255.0).text("To"));
            *low = low.min(*high - 1.0).max(0.0);
            if *high <= *low {
                *high = top;
            }
        });
    CollapsingHeader::new("Motion Effects")
        .default_open(true)
        .show(ui, |ui| {
            ui.weak("Of Path Blur and Spin Blur");
            percent(ui, "Strobe Strength", &mut b.strobe.strength);
            let flashes = Slider::new(&mut b.strobe.flashes, 1..=100);
            ui.add(flashes.text("Strobe Flashes"));
        });
    CollapsingHeader::new("Noise")
        .default_open(true)
        .show(ui, |ui| {
            let n = &mut b.noise;
            ui.checkbox(&mut n.on, "Add Noise")
                .on_hover_text("Gives blurred places the grain back that they lost");
            ui.add_enabled_ui(n.on, |ui| {
                let now = Grain::ALL.iter().find(|g| g.0 == n.kind);
                ComboBox::from_label("Kind")
                    .selected_text(now.map_or("", |g| g.1))
                    .show_ui(ui, |ui| {
                        for (kind, name) in Grain::ALL {
                            ui.selectable_value(&mut n.kind, kind, name);
                        }
                    });
                percent(ui, "Amount", &mut n.amount);
                ui.add_enabled_ui(n.kind == Grain::Film, |ui| {
                    let size = Slider::new(&mut n.size, 0.5..=20.0).max_decimals(1);
                    ui.add(size.suffix(" px").text("Size"));
                    percent(ui, "Roughness", &mut n.rough);
                });
                percent(ui, "Color", &mut n.color);
                percent(ui, "Highlights", &mut n.highlights);
            });
        });
}
