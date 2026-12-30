//! The choices on the right of Save for Web.

use crate::widgets::Slider;
use egui::{ComboBox, DragValue, Ui};
use photogon_core::io::MetaKeep;
use photogon_core::transform::Method;

use super::WebDialog;
use crate::color_picker::solid_box;
use crate::panels::named;
use crate::settings::{WEB_PRESETS, WebKind};

pub(super) fn show(ui: &mut Ui, d: &mut WebDialog) {
    preset(ui, d);
    ui.separator();
    format(ui, d);
    ui.separator();
    ui.checkbox(&mut d.set.srgb, "Convert to sRGB");
    ui.checkbox(&mut d.set.profile, "Embed Color Profile");
    let metas = [
        (MetaKeep::None, "None"),
        (MetaKeep::Contact, "Copyright and Contact Info"),
        (MetaKeep::All, "All"),
    ];
    ui.label("Metadata");
    let now = metas.iter().find(|m| m.0 == d.set.metadata);
    let combo = ComboBox::from_id_salt("web-meta")
        .width(200.0)
        .selected_text(now.map_or("", |m| m.1))
        .show_ui(ui, |ui| {
            for (keep, name) in metas {
                ui.selectable_value(&mut d.set.metadata, keep, name);
            }
        });
    named::combo(combo.response, "Metadata");
    ui.separator();
    size(ui, d);
}

fn preset(ui: &mut Ui, d: &mut WebDialog) {
    ui.label("Preset");
    let combo = ComboBox::from_id_salt("web-preset")
        .width(200.0)
        .height(360.0)
        .selected_text(d.set.preset().unwrap_or("[Unnamed]"))
        .show_ui(ui, |ui| {
            for (n, preset) in WEB_PRESETS.iter().enumerate() {
                let here = d.set.preset() == Some(preset.0);
                if ui.selectable_label(here, preset.0).clicked() {
                    d.set.use_preset(n);
                }
            }
        });
    named::combo(combo.response, "Preset");
}

fn format(ui: &mut Ui, d: &mut WebDialog) {
    let s = &mut d.set;
    let now = WebKind::ALL.iter().find(|k| k.0 == s.kind);
    let combo = ComboBox::from_id_salt("web-kind")
        .width(200.0)
        .selected_text(now.map_or("", |k| k.1))
        .show_ui(ui, |ui| {
            for (kind, name) in WebKind::ALL {
                ui.selectable_value(&mut s.kind, kind, name);
            }
        });
    named::combo(combo.response, "Optimized file format");
    if s.kind == WebKind::Jpeg {
        ui.horizontal(|ui| {
            let label = ui.label("Quality");
            ui.spacing_mut().slider_width = 100.0;
            ui.add(Slider::new(&mut s.quality, 1..=100))
                .labelled_by(label.id);
        });
        ui.checkbox(&mut s.progressive, "Progressive");
        ui.checkbox(&mut s.optimized, "Optimized");
    } else if s.kind == WebKind::Gif && d.animated {
        ui.weak("Every frame of the timeline goes in, each with its own 256 colors.");
    }
    if s.kind.table() && !(s.kind == WebKind::Gif && d.animated) {
        ui.horizontal(|ui| {
            let label = ui.label("Colors");
            ui.add(DragValue::new(&mut s.colors).range(2..=256))
                .labelled_by(label.id);
        });
        ui.checkbox(&mut s.dither, "Dither")
            .on_hover_text("Mixes the colors there are, so that soft shades do not show steps");
    }
    if s.kind != WebKind::Jpeg {
        ui.checkbox(&mut s.transparency, "Transparency");
    }
    ui.horizontal(|ui| {
        ui.label("Matte");
        solid_box(ui, "Matte color", &mut s.matte)
            .on_hover_text("What see-through parts are laid on");
    });
}

fn size(ui: &mut Ui, d: &mut WebDialog) {
    ui.strong("Image Size");
    let own = (
        f64::from(d.original.width.max(1)),
        f64::from(d.original.height.max(1)),
    );
    let mut set = None;
    ui.horizontal(|ui| {
        let (mut w, mut h) = d.size;
        let label = ui.label("W:");
        let field = DragValue::new(&mut w).range(1..=30_000).suffix(" px");
        if ui.add(field).labelled_by(label.id).changed() {
            set = Some(f64::from(w) / own.0);
        }
        let label = ui.label("H:");
        let field = DragValue::new(&mut h).range(1..=30_000).suffix(" px");
        if ui.add(field).labelled_by(label.id).changed() {
            set = Some(f64::from(h) / own.1);
        }
    });
    ui.horizontal(|ui| {
        let label = ui.label("Percent:");
        let mut percent = f64::from(d.size.0) / own.0 * 100.0;
        let field = DragValue::new(&mut percent)
            .range(0.01..=10_000.0)
            .max_decimals(2)
            .suffix("%");
        if ui.add(field).labelled_by(label.id).changed() {
            set = Some(percent / 100.0);
        }
    });
    if let Some(scale) = set {
        let edge = |v: f64| (v * scale).round().clamp(1.0, 30_000.0) as u32;
        d.size = (edge(own.0), edge(own.1));
    }
    let combo = ComboBox::from_id_salt("web-method")
        .width(200.0)
        .selected_text(d.method.label())
        .show_ui(ui, |ui| {
            for (method, name) in Method::ALL {
                ui.selectable_value(&mut d.method, method, name);
            }
        });
    named::combo(combo.response, "How the size is changed");
}
