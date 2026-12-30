//! Masks and the look of the picture in the Liquify window.

use super::side::percent;
use super::{Behind, Work};
use crate::icons::{self, Icon};
use crate::widgets::ComboBox;
use egui::{Button, Ui};
use photogon_core::filter::liquify::Hold;

pub(super) fn masks(ui: &mut Ui, w: &mut Work) {
    ui.strong("Mask Options");
    let layer = w.doc.layer(w.layer);
    let has = [
        w.doc.selection.is_some(),
        true,
        layer.is_some_and(|l| l.mask.is_some()),
    ];
    let names = ["Selection", "Transparency", "Layer Mask"];
    let ways = [
        ("Replace Selection", Hold::Replace, Icon::SelNew),
        ("Add to Selection", Hold::Add, Icon::SelAdd),
        ("Subtract from Selection", Hold::Subtract, Icon::SelSub),
        ("Intersect with Selection", Hold::Intersect, Icon::SelInt),
        ("Invert Selection", Hold::Exclude, Icon::Invert),
    ];
    let mut chosen = None;
    ui.horizontal(|ui| {
        for (name, how, icon) in ways {
            let button = icons::button(ui, icon, name, false, 26.0);
            egui::Popup::menu(&button).show(|ui| {
                for (i, name) in names.into_iter().enumerate() {
                    if ui.add_enabled(has[i], Button::new(name)).clicked() {
                        chosen = Some((how, i));
                    }
                }
            });
        }
    });
    if let Some((how, from)) = chosen {
        w.note();
        let (doc, id) = (&w.doc, w.layer);
        let layer = doc.layer(id);
        w.mesh.freeze(how, |x, y| {
            let (x, y) = (x as i32, y as i32);
            let own = |l: &photogon_core::Layer| {
                let (ox, oy) = l.props.offset;
                (x - ox, y - oy)
            };
            match (from, &doc.selection, layer) {
                (0, Some(s), _) => f32::from(s.get(x, y)) / 255.0,
                (1, _, Some(l)) => l.pixels.get(own(l).0, own(l).1)[3],
                (_, _, Some(l)) => l
                    .mask
                    .as_ref()
                    .map_or(0.0, |m| f32::from(m.get(own(l).0, own(l).1)) / 255.0),
                _ => 0.0,
            }
        });
    }
    ui.horizontal(|ui| {
        let mut set = |ui: &mut Ui, name: &str, how: fn(f32) -> f32| {
            if ui.button(name).clicked() {
                w.note();
                w.mesh.freeze_all(how);
            }
        };
        set(ui, "None", |_| 0.0);
        set(ui, "Mask All", |_| 1.0);
        set(ui, "Invert All", |v| 1.0 - v);
    });
}

pub(super) fn view(ui: &mut Ui, w: &mut Work) {
    ui.strong("View Options");
    ui.checkbox(&mut w.look.picture, "Show Image");
    ui.checkbox(&mut w.look.mask, "Show Mask");
    ui.checkbox(&mut w.look.mesh, "Show Mesh");
    if w.look.mesh {
        let sizes = ["Small", "Medium", "Large"];
        ComboBox::from_label("Mesh Size")
            .selected_text(sizes[w.look.cells.min(2)])
            .show_ui(ui, |ui| {
                for (i, name) in sizes.into_iter().enumerate() {
                    ui.selectable_value(&mut w.look.cells, i, name);
                }
            });
    }
}

pub(super) fn behind(ui: &mut Ui, w: &mut Work) {
    let b = &mut w.backdrop;
    if ui.checkbox(&mut b.on, "Show Backdrop").changed() && b.opacity == 0.0 {
        b.opacity = 50.0;
    }
    if !b.on {
        return;
    }
    let name = |id| w.doc.layer(id).map(|l| l.props.name.clone());
    let shown = b.layer.and_then(name);
    ComboBox::from_label("Use")
        .selected_text(shown.unwrap_or_else(|| "All Layers".into()))
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut b.layer, None, "All Layers");
            for row in w.doc.all_rows() {
                if let Some(name) = name(row.id) {
                    ui.selectable_value(&mut b.layer, Some(row.id), name);
                }
            }
        });
    let modes = [
        (Behind::InFront, "In Front"),
        (Behind::Behind, "Behind"),
        (Behind::Blend, "Blend"),
    ];
    let now = modes.iter().find(|m| m.0 == b.how).map_or("", |m| m.1);
    ComboBox::from_label("Mode")
        .selected_text(now)
        .show_ui(ui, |ui| {
            for (how, name) in modes {
                ui.selectable_value(&mut b.how, how, name);
            }
        });
    percent(ui, "Opacity", &mut b.opacity, 0.0);
}
