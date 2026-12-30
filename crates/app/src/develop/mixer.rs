//! Color Mixer: eight ranges of hue, and single colors picked from the
//! picture.

use egui::{Color32, Sense, Stroke, StrokeKind, Ui, vec2};

use super::picks::POINTS;
use super::rows::{part, row};
use super::session::{Pick, Session};
use crate::icons::{self, Icon};
use crate::theme;

const HUES: [(&str, [u8; 3]); 8] = [
    ("Reds", [225, 60, 60]),
    ("Oranges", [235, 145, 50]),
    ("Yellows", [230, 215, 60]),
    ("Greens", [70, 180, 75]),
    ("Aquas", [70, 195, 195]),
    ("Blues", [70, 105, 230]),
    ("Purples", [145, 80, 215]),
    ("Magentas", [220, 75, 175]),
];

const TABS: [&str; 4] = ["Hue", "Saturation", "Luminance", "Point Color"];

fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

fn mixed(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t)
}

pub(super) fn show(s: &mut Session, ui: &mut Ui) {
    ui.horizontal_wrapped(|ui| {
        for (i, name) in TABS.into_iter().enumerate() {
            if ui.selectable_label(s.side.mixer == i, name).clicked() {
                s.side.mixer = i;
                if matches!(s.pick, Some(Pick::Mixer(_))) {
                    s.pick = (i < 3).then_some(Pick::Mixer(i));
                }
            }
        }
    });
    let which = s.side.mixer;
    if which == 3 {
        return point(s, ui);
    }
    ui.horizontal(|ui| {
        let on = matches!(s.pick, Some(Pick::Mixer(_)));
        let tip = "Drag up and down on a color of the picture to change it";
        if icons::button(ui, Icon::Adjust, tip, on, 22.0).clicked() {
            s.pick = (!on).then_some(Pick::Mixer(which));
        }
        ui.weak("On the picture");
    });
    for (i, (name, own)) in HUES.into_iter().enumerate() {
        let c = rgb(own);
        let near = |by: usize| rgb(HUES[(i + by) % 8].1);
        let rail = match which {
            0 => [mixed(c, near(7), 0.7), c, mixed(c, near(1), 0.7)],
            1 => [
                Color32::from_gray(128),
                mixed(Color32::from_gray(128), c, 0.6),
                c,
            ],
            _ => [
                mixed(c, Color32::BLACK, 0.8),
                c,
                mixed(c, Color32::WHITE, 0.7),
            ],
        };
        let v = &mut s.now().mixer[i][which];
        row(ui, name, v, (-100.0, 100.0), 0.0, Some(&rail));
    }
}

/// The color a point shows once shifted, roughly, for its swatch.
fn swatch(c: [f32; 3]) -> Color32 {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    Color32::from_rgb(byte(c[0]), byte(c[1]), byte(c[2]))
}

fn point(s: &mut Session, ui: &mut Ui) {
    let count = s.photo().now.points.len();
    ui.horizontal(|ui| {
        let on = s.pick == Some(Pick::Point);
        let more = count < POINTS;
        ui.add_enabled_ui(more, |ui| {
            let tip = "Pick a color from the picture";
            if icons::button(ui, Icon::Eyedropper, tip, on, 24.0).clicked() {
                s.pick = (!on).then_some(Pick::Point);
            }
        });
        for i in 0..count {
            let c = swatch(s.photo().now.points[i].color);
            let (r, response) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::click());
            let chosen = s.side.point == i;
            response.widget_info(|| {
                let name = format!("Color {}", i + 1);
                egui::WidgetInfo::selected(egui::Role::Button, true, chosen, name)
            });
            ui.painter().rect_filled(r, 3.0, c);
            let edge = if chosen {
                theme::accent()
            } else {
                theme::edge()
            };
            let edge = Stroke::new(if chosen { 2.0 } else { 1.0 }, edge);
            ui.painter().rect_stroke(r, 3.0, edge, StrokeKind::Outside);
            if response.clicked() {
                s.side.point = i;
            }
        }
    });
    if count == 0 {
        ui.weak("Pick a color to change it without the others.");
        return;
    }
    let i = s.side.point.min(count - 1);
    s.side.point = i;
    let p = &mut s.now().points[i];
    let names = ["Hue Shift", "Saturation Shift", "Luminance Shift"];
    for (v, n) in p.shift.iter_mut().zip(names) {
        row(ui, n, v, (-100.0, 100.0), 0.0, None);
    }
    row(ui, "Range", &mut p.range, (0.0, 100.0), 50.0, None);
    part(ui, "COLOR");
    if ui.button("Remove Color").clicked() {
        s.now().points.remove(i);
        s.side.point = 0;
    }
}
