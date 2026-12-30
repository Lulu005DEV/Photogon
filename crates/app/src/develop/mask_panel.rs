//! The masks in a list, what they are made of, and their sliders.

use egui::{Button, RichText, Ui};
use photogon_core::develop::knobs::Part;
use photogon_core::develop::{KNOBS, Shape};
use photogon_core::doc::CombineOp;

use super::masks::Kind;
use super::rows::{knob, part, row, title};
use super::session::Session;
use crate::icons::{self, Icon};

fn kinds(ui: &mut Ui) -> Option<Kind> {
    let mut out = None;
    for (kind, name, key) in Kind::ALL {
        if ui.add(Button::new(name).shortcut_text(key)).clicked() {
            out = Some(kind);
            ui.close();
        }
    }
    out
}

pub(super) fn panel(s: &mut Session, ui: &mut Ui) {
    title(ui, "Masking");
    let new = ui.menu_button("Create New Mask", kinds).inner.flatten();
    if let Some(kind) = new {
        s.begin_mask(None, kind);
    }
    if let Some((_, kind)) = s.mask.adding {
        ui.weak(match kind {
            Kind::Linear => "Drag over the picture: full where you begin, nothing where you end.",
            Kind::Radial => "Drag from the middle outwards.",
            Kind::Subject | Kind::Sky => "Looking at the picture…",
            _ => "Click a color in the picture.",
        });
    }
    ui.separator();
    list(s, ui);
    let Some(at) = s.mask.at.filter(|i| *i < s.photo().now.masks.len()) else {
        s.mask.at = None;
        return;
    };
    parts(s, ui, at);
    shape(s, ui);
    ui.separator();
    sliders(s, ui);
}

fn list(s: &mut Session, ui: &mut Ui) {
    ui.checkbox(&mut s.mask.overlay, "Show Overlay (Y)");
    let (mut choose, mut turn) = (None, None);
    let at = s.mask.at;
    for (i, m) in s.photo().now.masks.iter().enumerate() {
        ui.horizontal(|ui| {
            let eye = if m.shown { Icon::Eye } else { Icon::EyeOff };
            if icons::button(ui, eye, "Mask visibility", false, 20.0).clicked() {
                turn = Some(i);
            }
            let name = if m.invert {
                format!("{} (inverted)", m.name)
            } else {
                m.name.clone()
            };
            let text = RichText::new(name);
            if ui.selectable_label(at == Some(i), text).clicked() {
                choose = Some(i);
            }
        });
    }
    if let Some(i) = turn {
        let m = &mut s.now().masks[i];
        m.shown = !m.shown;
    }
    if let Some(i) = choose {
        (s.mask.at, s.mask.part, s.mask.adding) = (Some(i), 0, None);
    }
}

fn parts(s: &mut Session, ui: &mut Ui, at: usize) {
    part(ui, "MADE OF");
    let mut choose = None;
    let m = &s.photo().now.masks[at];
    for (i, p) in m.parts.iter().enumerate() {
        let sign = match (i, p.op) {
            (0, _) => "",
            (_, CombineOp::Subtract) => "– ",
            (_, CombineOp::Intersect) => "× ",
            _ => "+ ",
        };
        let turned = if p.invert { " (inverted)" } else { "" };
        let text = format!("{sign}{}{turned}", p.shape.name());
        ui.horizontal(|ui| {
            ui.add_space(16.0);
            if ui.selectable_label(s.mask.part == i, text).clicked() {
                choose = Some(i);
            }
        });
    }
    if let Some(i) = choose {
        (s.mask.part, s.mask.adding) = (i, None);
    }
    ui.horizontal(|ui| {
        for (name, op) in [
            ("Add", CombineOp::Add),
            ("Subtract", CombineOp::Subtract),
            ("Intersect", CombineOp::Intersect),
        ] {
            if let Some(kind) = ui.menu_button(name, kinds).inner.flatten() {
                s.begin_mask(Some(op), kind);
            }
        }
    });
    ui.horizontal(|ui| {
        if ui.button("Invert Part").on_hover_text("X").clicked() {
            s.invert_part();
        }
        if ui
            .button("Invert Mask")
            .on_hover_text(crate::settings::keys("Alt+X"))
            .clicked()
        {
            s.invert_mask();
        }
    });
    ui.horizontal(|ui| {
        if ui.button("Delete Part").clicked() {
            s.drop_part();
        }
        if ui.button("Delete Mask").clicked() {
            s.drop_mask();
        }
    });
}

/// What the chosen part itself can be set to.
fn shape(s: &mut Session, ui: &mut Ui) {
    let brush = matches!(s.part_shape(), Some(Shape::Brush(_)));
    if brush {
        part(ui, "BRUSH");
        row(ui, "Size", &mut s.mask.size, (2.0, 3000.0), 300.0, None);
        row(ui, "Feather", &mut s.mask.feather, (0.0, 100.0), 60.0, None);
        row(ui, "Flow", &mut s.mask.flow, (1.0, 100.0), 100.0, None);
        ui.checkbox(&mut s.mask.erase, "Erase")
            .on_hover_text(crate::settings::keys("Alt changes over for one stroke"));
        return;
    }
    match s.part_shape_mut() {
        Some(Shape::Radial { feather, .. }) => {
            part(ui, "RADIAL GRADIENT");
            row(ui, "Feather", feather, (0.0, 100.0), 50.0, None);
        }
        Some(Shape::Color { picked, range }) => {
            part(ui, "COLOR RANGE");
            row(ui, "Refine", range, (0.0, 100.0), 50.0, None);
            ui.weak(format!(
                "{} of 5 colors. Click another; Shift+click adds one.",
                picked.len()
            ));
        }
        Some(Shape::Luminance(l)) => {
            part(ui, "LUMINANCE RANGE");
            let names = ["Dark Falloff", "From", "To", "Light Falloff"];
            let start = [0.5, 0.65, 1.0, 1.0];
            for i in 0..4 {
                let mut v = l[i] * 100.0;
                if row(ui, names[i], &mut v, (0.0, 100.0), start[i] * 100.0, None) {
                    l[i] = v / 100.0;
                    // The four stay in order.
                    (0..i).for_each(|k| l[k] = l[k].min(l[i]));
                    (i + 1..4).for_each(|k| l[k] = l[k].max(l[i]));
                }
            }
        }
        _ => {}
    }
}

fn sliders(s: &mut Session, ui: &mut Ui) {
    let Some(m) = s.mask_mut() else {
        return;
    };
    let mut moved = row(ui, "Amount", &mut m.amount, (0.0, 200.0), 100.0, None);
    for (group, name) in [
        (Part::Light, "LIGHT"),
        (Part::Color, "COLOR"),
        (Part::Effects, "EFFECTS"),
        (Part::Detail, "DETAIL"),
    ] {
        part(ui, name);
        for (i, k) in KNOBS.iter().enumerate() {
            if k.part == group && k.on.1 {
                moved |= knob(ui, &mut m.knobs, i);
            }
        }
    }
    if ui.button("Reset Sliders").clicked() {
        m.knobs = Default::default();
        m.amount = 100.0;
    }
    if moved {
        // Out of the way, to see what the slider does.
        s.mask.overlay = false;
    }
}
