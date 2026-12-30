//! The settings of the Heal and Red Eye tools.

use egui::{Key, Ui};
use photogon_core::develop::settings::RepairKind;

use super::repairs::{is_eye, mine};
use super::rows::{row, title};
use super::session::Session;
use crate::widgets::ComboBox;

pub(super) fn panel(s: &mut Session, ui: &mut Ui) {
    let eye = is_eye(s.kit);
    title(ui, if eye { "Red Eye" } else { "Heal" });
    let chosen = s
        .repair
        .chosen
        .and_then(|i| s.photo().now.repairs.get(i).cloned());
    let chosen = chosen.filter(|r| mine(s.kit, r));
    let long = s
        .photo()
        .ready()
        .map_or(1.0, |p| p.size().0.max(p.size().1) as f32);
    let mut size = chosen
        .as_ref()
        .map_or(s.repair.size, |r| r.size * long * 2.0);
    if eye {
        ui.weak("Drag from the middle of an eye outwards, or click on it.");
    } else {
        let mut kind = chosen.as_ref().map_or(s.repair.kind, |r| r.kind);
        let name = |k| {
            if k == RepairKind::Clone {
                "Clone"
            } else {
                "Heal"
            }
        };
        ComboBox::from_label("Mode")
            .selected_text(name(kind))
            .show_ui(ui, |ui| {
                for k in [RepairKind::Heal, RepairKind::Clone] {
                    if ui.selectable_value(&mut kind, k, name(k)).clicked() {
                        s.repair.kind = kind;
                        s.change_repair(|r| r.kind = kind);
                    }
                }
            });
    }
    if row(ui, "Size", &mut size, (2.0, 1000.0), 60.0, None) {
        s.repair.size = size;
        s.change_repair(|r| r.size = size / 2.0 / long);
    }
    if !eye {
        let mut soft = chosen.as_ref().map_or(s.repair.feather, |r| r.feather);
        if row(ui, "Feather", &mut soft, (0.0, 100.0), 50.0, None) {
            s.repair.feather = soft;
            s.change_repair(|r| r.feather = soft);
        }
        let mut much = chosen.as_ref().map_or(s.repair.opacity, |r| r.opacity);
        if row(ui, "Opacity", &mut much, (0.0, 100.0), 100.0, None) {
            s.repair.opacity = much;
            s.change_repair(|r| r.opacity = much);
        }
    }
    ui.checkbox(&mut s.repair.marks, "Overlay")
        .on_hover_text("Shows where the repairs are (V)");
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if ui
            .add_enabled(chosen.is_some(), egui::Button::new("Delete"))
            .clicked()
        {
            s.drop_repair();
        }
        let kit = s.kit;
        if ui.button("Reset").clicked() {
            s.now().repairs.retain(|r| !mine(kit, r));
            s.repair.chosen = None;
        }
    });
    if chosen.is_some() && !eye && ui.input(|i| i.key_pressed(Key::Slash)) {
        // Looks for another place.
        s.change_repair(|r| r.from = None);
    }
}
