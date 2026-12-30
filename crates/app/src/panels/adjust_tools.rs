//! What Levels and Curves have around their graphs: presets, the channel
//! menu, Auto, the eyedroppers and the on-image tool.

use egui::{Color32, ComboBox, Stroke, StrokeKind, Ui, vec2};
use photogon_core::adjust::dropper::{self, Tone};
use photogon_core::adjust::{
    Adjustment, CURVES_PRESETS, CurvePoints, CurvesSet, Histogram, LEVELS_PRESETS, LevelsSet,
    color_presets, curves_preset, levels_preset,
};

use super::adjust_session::{Pick, Session};
use super::{auto_options, curve, curve_pencil, dots, levels, named};
use crate::icons::{self, Icon};

/// The button of the tool that changes an adjustment by dragging on the
/// picture.
pub fn hand(ui: &mut Ui, tip: &str, s: &mut Session) {
    let on = s.pick == Some(Pick::Hand);
    let name = format!("On-image adjustment tool: {tip}");
    if icons::prim_button(ui, icons::ON_IMAGE, &name, on, 24.0).clicked() {
        s.pick = (!on).then_some(Pick::Hand);
    }
}

/// Black, gray and white eyedroppers, one below the other.
fn eyedroppers(ui: &mut Ui, s: &mut Session) {
    for (tone, color, tip) in [
        (
            Tone::Black,
            Color32::BLACK,
            "Set black point: click a pixel that should become black",
        ),
        (
            Tone::Gray,
            Color32::from_gray(128),
            "Set gray point: click a pixel that should become mid gray",
        ),
        (
            Tone::White,
            Color32::WHITE,
            "Set white point: click a pixel that should become white",
        ),
    ] {
        let on = s.pick == Some(Pick::Tone(tone));
        let response = icons::button(ui, Icon::Eyedropper, tip, on, 24.0);
        let dot = egui::Rect::from_min_size(
            response.rect.right_bottom() - vec2(10.0, 10.0),
            vec2(7.0, 7.0),
        );
        ui.painter().rect_filled(dot, 1.0, color);
        let edge = Stroke::new(1.0, crate::theme::text_dim());
        ui.painter()
            .rect_stroke(dot, 1.0, edge, StrokeKind::Outside);
        if response.clicked() {
            s.pick = (!on).then_some(Pick::Tone(tone));
        }
    }
}

/// The presets, and Load Preset at the end; whether that was chosen.
fn presets<T: PartialEq>(
    ui: &mut Ui,
    all: &mut T,
    names: &[&str],
    make: impl Fn(&str) -> T,
    load: &mut bool,
) {
    let label = ui.label("Preset");
    let now = names.iter().find(|n| make(n) == *all);
    ComboBox::from_id_salt("adjustment-preset")
        .selected_text(now.copied().unwrap_or("Custom"))
        .width(150.0)
        .height(360.0)
        .show_ui(ui, |ui| {
            for name in names {
                if ui.selectable_label(Some(name) == now, *name).clicked() {
                    *all = make(name);
                }
            }
            ui.separator();
            *load |= ui.selectable_label(false, "Load Preset…").clicked();
        })
        .response
        .labelled_by(label.id);
}

/// The presets of the adjustments that have no channels of their own.
pub fn named_presets(ui: &mut Ui, a: &mut Adjustment) {
    let all = color_presets(a);
    if all.is_empty() {
        return;
    }
    let now = all.iter().find(|p| p.1 == *a).map_or("Custom", |p| p.0);
    crate::widgets::ComboBox::from_label("Preset")
        .selected_text(now)
        .width(150.0)
        .height(360.0)
        .show_ui(ui, |ui| {
            for (name, settings) in all {
                if ui.selectable_label(name == now, name).clicked() {
                    *a = settings;
                }
            }
        });
}

/// A dot for each channel, and Auto beside them. The levels Auto came to.
fn channel_row(ui: &mut Ui, can: bool, s: &mut Session) -> Option<LevelsSet> {
    ui.horizontal(|ui| {
        // Lab has no curve for all of it, only one for each channel.
        let first = usize::from(s.channels[0] == "Lab");
        let mut channel = s.channel.clamp(first, s.channels.len() - 1);
        dots::row(ui, "Channel", s.channels, first, &mut channel);
        s.show_channel(channel);
        auto_options::button(ui, can, s);
    });
    auto_options::answer(s)
}

/// The eyedroppers on the left and a graph on the right.
fn beside(ui: &mut Ui, s: &mut Session, graph: impl FnOnce(&mut Ui, &mut Session)) {
    ui.with_layout(egui::Layout::left_to_right(egui::Align::TOP), |ui| {
        ui.vertical(|ui| {
            ui.set_width(24.0);
            eyedroppers(ui, s);
        });
        ui.vertical(|ui| graph(ui, s));
    });
}

pub fn levels(ui: &mut Ui, all: &mut LevelsSet, histogram: Option<&Histogram>, s: &mut Session) {
    ui.horizontal(|ui| presets(ui, all, &LEVELS_PRESETS, levels_preset, &mut s.load));
    super::adjust_load::note(ui, s);
    if let Some(auto) = channel_row(ui, histogram.is_some(), s) {
        *all = auto;
    }
    beside(ui, s, |ui, s| {
        let at = s.channel;
        let color = dots::color(s.channels[at]);
        levels::editor(ui, &mut all[at], histogram.map(|h| &h[at]), color);
    });
}

pub fn curves(ui: &mut Ui, all: &mut CurvesSet, histogram: Option<&Histogram>, s: &mut Session) {
    ui.horizontal(|ui| {
        hand(ui, "drag up or down on the picture to change its tone", s);
        presets(ui, all, &CURVES_PRESETS, curves_preset, &mut s.load);
    });
    super::adjust_load::note(ui, s);
    if let Some(auto) = channel_row(ui, histogram.is_some(), s) {
        *all = std::array::from_fn(|i| dropper::curve_from_levels(&auto[i]));
        s.point = None;
    }
    beside(ui, s, |ui, s| {
        let at = s.channel;
        let mut others = Vec::new();
        if at == 0 {
            // The whole picture's graph shows what each channel does on its own.
            for (points, name) in all.iter().zip(s.channels).skip(1) {
                if let Some(c) = dots::color(name).filter(|_| !is_straight(points)) {
                    others.push((c, points.clone()));
                }
            }
        }
        curve::editor(ui, &mut all[at], histogram.map(|h| &h[at]), &others, s);
        numbers(ui, &mut all[at], s);
        ui.horizontal(|ui| curve_pencil::buttons(ui, &mut all[at], s));
    });
}

fn is_straight(points: &CurvePoints) -> bool {
    points.iter().all(|p| p.0 == p.1)
}

/// Input and Output of the chosen point.
fn numbers(ui: &mut Ui, points: &mut CurvePoints, s: &Session) {
    let at = s.point.filter(|&i| i < points.len());
    let mut p = at.map_or((0, 0), |i| points[i]);
    ui.horizontal(|ui| {
        ui.add_enabled_ui(at.is_some(), |ui| {
            for (name, v) in [("Input", &mut p.0), ("Output", &mut p.1)] {
                ui.label(format!("{name}:"));
                let mut n = i32::from(*v);
                let r = ui.add(egui::DragValue::new(&mut n).range(0..=255));
                named::number(r, name, f64::from(*v));
                *v = n.clamp(0, 255) as u8;
            }
        })
        .response
        .on_disabled_hover_text("Click a point of the curve first");
    });
    if let Some(i) = at
        && points[i] != p
    {
        points.remove(i);
        p.0 = curve::between(points, i, p.0);
        points.insert(i, p);
    }
}
