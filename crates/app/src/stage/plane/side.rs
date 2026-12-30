//! The tools at the left of the Vanishing Point window and the settings at
//! its right.

use egui::{Button, RichText, Ui};
use photogon_core::vanish::Heal;

use super::{Kit, Work, floats};
use crate::app::PhotogonApp;
use crate::icons::{self, Icon};
use crate::theme;
use crate::widgets::{ComboBox, Slider};

const KITS: [(Kit, Icon, &str); 9] = [
    (Kit::Edit, Icon::DirectSelect, "Edit Plane Tool (V)"),
    (Kit::Create, Icon::WarpGrid, "Create Plane Tool (C)"),
    (Kit::Marquee, Icon::RectSelect, "Marquee Tool (M)"),
    (Kit::Stamp, Icon::Stamp, "Stamp Tool (S)"),
    (Kit::Brush, Icon::Brush, "Brush Tool (B)"),
    (Kit::Transform, Icon::Move, "Transform Tool (T)"),
    (Kit::Eyedropper, Icon::Eyedropper, "Eyedropper Tool (I)"),
    (Kit::Hand, Icon::Hand, "Hand Tool (H)"),
    (Kit::Zoom, Icon::Zoom, "Zoom Tool (Z)"),
];

pub(super) fn tools(ui: &mut Ui, w: &mut Work) {
    ui.add_space(6.0);
    let any = w.sheets.iter().any(Option::is_some);
    ui.vertical_centered(|ui| {
        for (kit, icon, name) in KITS {
            let free = any || matches!(kit, Kit::Create | Kit::Hand | Kit::Zoom | Kit::Eyedropper);
            ui.add_enabled_ui(free, |ui| {
                if icons::button(ui, icon, name, w.kit == kit, 32.0).clicked() {
                    w.take_kit(kit);
                }
            });
        }
    });
}

/// What to do next, for the line at the bottom.
pub(super) fn hint(w: &Work) -> &'static str {
    if !w.note.is_empty() {
        return w.note;
    }
    match w.kit {
        Kit::Create => "Click the four corners of something flat, like a wall or a floor.",
        Kit::Edit => {
            "Drag corners and sides. Ctrl+drag the middle of a side to fold another plane off it."
        }
        Kit::Marquee => {
            "Drag an area. Alt+drag it to move a copy, Ctrl+drag to fill it from somewhere else."
        }
        Kit::Stamp => "Alt+click where to copy from, then paint. Shift+click draws straight.",
        Kit::Brush => "Paints along the planes. [ and ] change the size.",
        Kit::Transform => "Drag to move, the handles to resize, outside to turn. Shift keeps even.",
        Kit::Eyedropper => "Click a color for the brush.",
        Kit::Hand | Kit::Zoom => "",
    }
}

fn slider(ui: &mut Ui, name: &str, value: &mut f32, high: f32, unit: &str) -> bool {
    let slider = Slider::new(value, 0.0..=high).max_decimals(0).suffix(unit);
    ui.add(slider.text(name)).changed()
}

const HEALS: [(Heal, &str); 3] = [
    (Heal::Off, "Off"),
    (Heal::Luminance, "Luminance"),
    (Heal::On, "On"),
];

fn heal(ui: &mut Ui, heal: &mut Heal) -> bool {
    let before = *heal;
    let name = HEALS.iter().find(|h| h.0 == before).map_or("", |h| h.1);
    ComboBox::from_label("Heal")
        .selected_text(name)
        .show_ui(ui, |ui| {
            for (h, name) in HEALS {
                ui.selectable_value(heal, h, name);
            }
        });
    *heal != before
}

pub(super) fn controls(app: &PhotogonApp, ui: &mut Ui, w: &mut Work) {
    ui.add_space(4.0);
    match w.kit {
        Kit::Edit | Kit::Create => planes(ui, w),
        Kit::Marquee | Kit::Transform => area(ui, w),
        Kit::Stamp | Kit::Brush => brush(ui, w),
        Kit::Eyedropper | Kit::Hand | Kit::Zoom => {}
    }
    ui.separator();
    ui.strong("Picture on a plane");
    ui.weak(crate::settings::keys(
        "Ctrl+V lays what is on the clipboard on the chosen plane.",
    ));
    let any = w.sheets.iter().any(Option::is_some);
    ui.add_enabled_ui(any, |ui| {
        w.load |= ui.button("Picture from a File…").clicked();
        let others = app.tabs.iter().filter(|t| t.id != w.tab);
        let mut chosen = None;
        ui.menu_button("Open Picture", |ui| {
            let mut none = true;
            for t in others {
                none = false;
                if ui.button(&t.name).clicked() {
                    chosen = Some(floats::whole(&t.doc));
                    ui.close();
                }
            }
            if none {
                ui.weak("No other picture is open.");
            }
        });
        if let Some(picture) = chosen {
            w.drop_in(picture);
        }
    });
    if !w.note.is_empty() {
        ui.add_space(6.0);
        ui.add(
            egui::Label::new(RichText::new(crate::settings::keys(w.note)).color(theme::accent()))
                .wrap(),
        );
    }
}

fn planes(ui: &mut Ui, w: &mut Work) {
    ui.strong("Planes");
    let grid = Slider::new(&mut w.squares, 2.0..=60.0).max_decimals(0);
    ui.add(grid.text("Grid Squares"));
    let own = w.chosen_angle();
    let mut angle = own.unwrap_or(w.angle);
    let slider = Slider::new(&mut angle, -180.0..=180.0)
        .max_decimals(1)
        .suffix("°");
    let response = ui.add(slider.text("Angle")).on_hover_text(
        "90 folds away like the next side of a box, -90 towards you, 0 goes on flat",
    );
    if response.drag_started() || response.changed() && !response.dragged() {
        w.note_step();
    }
    if response.changed() {
        w.set_angle(angle);
    }
    let chosen = w.chosen.is_some();
    if ui
        .add_enabled(chosen, Button::new("Delete Plane"))
        .clicked()
    {
        w.drop_plane();
    }
    let odd = |i: usize| {
        w.sheets
            .get(i)
            .and_then(Option::as_ref)
            .is_some_and(|s| !s.sound)
    };
    if w.chosen.is_some_and(|c| odd(c.0)) {
        ui.colored_label(
            theme::accent(),
            "No camera sees a rectangle like this. The plane works, but planes folded off it \
             may lean.",
        );
    }
}

fn area(ui: &mut Ui, w: &mut Work) {
    ui.strong(if w.kit == Kit::Marquee {
        "Marquee"
    } else {
        "Transform"
    });
    let m = &mut w.marquee;
    let mut changed = slider(ui, "Feather", &mut m.feather, 200.0, " px");
    changed |= slider(ui, "Opacity", &mut m.opacity, 100.0, "%");
    changed |= heal(ui, &mut m.heal);
    if w.kit == Kit::Marquee {
        ComboBox::from_label("Move Mode")
            .selected_text(if m.fills { "Source" } else { "Destination" })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut m.fills, false, "Destination");
                ui.selectable_value(&mut m.fills, true, "Source");
            });
    }
    if let Some((i, mut f)) = w.marquee.float.take() {
        ui.horizontal(|ui| {
            for (k, name) in ["Flip Across", "Flip Down"].into_iter().enumerate() {
                let mut on = f.flip[k];
                if ui.toggle_value(&mut on, name).changed() {
                    w.marquee.float = Some((i, f.clone()));
                    w.note_step();
                    f.flip[k] = on;
                }
            }
        });
        if changed {
            w.dress(&mut f);
        }
        w.marquee.float = Some((i, f));
        if ui.button("Lay Down").clicked() {
            w.note_step();
            w.lay_down();
        }
    }
}

fn brush(ui: &mut Ui, w: &mut Work) {
    let stamp = w.kit == Kit::Stamp;
    ui.strong(if stamp { "Stamp" } else { "Brush" });
    let b = &mut w.brush;
    let size = Slider::new(&mut b.size, 1.0..=2000.0).logarithmic(true);
    ui.add(size.max_decimals(0).suffix(" px").text("Diameter"));
    slider(ui, "Hardness", &mut b.hardness, 100.0, "%");
    slider(ui, "Opacity", &mut b.opacity, 100.0, "%");
    heal(ui, &mut b.heal);
    if stamp {
        ui.checkbox(&mut b.aligned, "Aligned");
    } else {
        ui.horizontal(|ui| {
            ui.label("Color");
            crate::color_picker::color_box(ui, "Brush color", &mut b.color);
        });
    }
}
