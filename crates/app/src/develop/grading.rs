//! Color Grading: a wheel each for the shadows, midtones and highlights and
//! one for everything, and tables of colors.

use egui::{Color32, Mesh, Pos2, Sense, Shape, Stroke, Ui, vec2};
use photogon_core::adjust::Lookup;
use photogon_core::develop::settings::Lut;
use photogon_core::develop::{Wheel, encode};

use super::rows::{part, row};
use super::session::Session;
use crate::app::PhotogonApp;
use crate::theme;

const NAMES: [&str; 4] = ["Shadows", "Midtones", "Highlights", "Global"];
/// The most tables.
const TABLES: usize = 3;

/// A bright color of this hue, as the engine turns them: a wheel in Oklab.
fn hue_color(hue: f32, much: f32) -> Color32 {
    let (sin, cos) = hue.to_radians().sin_cos();
    let (a, b, l) = (cos * 0.13 * much, sin * 0.13 * much, 0.74);
    let r = l + 0.396_337_8 * a + 0.215_803_8 * b;
    let g = l - 0.105_561_35 * a - 0.063_854_17 * b;
    let c = l - 0.089_484_18 * a - 1.291_485_5 * b;
    let [r, g, c] = [r, g, c].map(|v| v * v * v);
    let rgb = [
        4.076_741_7 * r - 3.307_711_6 * g + 0.230_969_94 * c,
        -1.268_438 * r + 2.609_757_4 * g - 0.341_319_4 * c,
        -0.004_196_086 * r - 0.703_418_6 * g + 1.707_614_7 * c,
    ];
    let [r, g, b] = rgb.map(|v| (encode(v.clamp(0.0, 1.0)) * 255.0) as u8);
    Color32::from_rgb(r, g, b)
}

fn disc(ui: &Ui, c: Pos2, r: f32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(c, hue_color(0.0, 0.0));
    let n = 72;
    for i in 0..=n {
        let hue = i as f32 / n as f32 * 360.0;
        mesh.colored_vertex(on_wheel(c, r, hue, 100.0), hue_color(hue, 1.0));
        if i > 0 {
            mesh.add_triangle(0, i, i + 1);
        }
    }
    ui.painter().add(Shape::mesh(mesh));
    ui.painter()
        .circle_stroke(c, r, Stroke::new(1.0, theme::edge()));
}

/// Hues go round against the clock from the right, as on a color wheel.
fn on_wheel(c: Pos2, r: f32, hue: f32, saturation: f32) -> Pos2 {
    let (sin, cos) = hue.to_radians().sin_cos();
    c + vec2(cos, -sin) * r * saturation / 100.0
}

fn wheel(ui: &mut Ui, name: &str, w: &mut Wheel, side: f32) {
    let (area, response) = ui.allocate_exact_size(vec2(side, side), Sense::click_and_drag());
    let text = format!("{name} wheel");
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, &text));
    let (c, r) = (area.center(), side / 2.0 - 5.0);
    if let Some(p) = response
        .interact_pointer_pos()
        .filter(|_| !response.double_clicked())
    {
        let v = p - c;
        let keep = ui.input(|i| i.modifiers);
        let hue = (-v.y).atan2(v.x).to_degrees().rem_euclid(360.0);
        if !keep.shift {
            w.hue = hue.round();
        }
        if !keep.command {
            w.saturation = (v.length() / r * 100.0).min(100.0).round();
        }
    }
    if response.double_clicked() {
        *w = Wheel::default();
    }
    disc(ui, c, r);
    let at = on_wheel(c, r, w.hue, w.saturation);
    ui.painter()
        .line_segment([c, at], Stroke::new(1.0, Color32::from_black_alpha(120)));
    ui.painter()
        .circle_filled(at, 6.0, hue_color(w.hue, w.saturation / 100.0));
    ui.painter()
        .circle_stroke(at, 6.0, Stroke::new(2.0, Color32::WHITE));
    ui.painter()
        .circle_stroke(at, 7.5, Stroke::new(1.0, Color32::from_black_alpha(150)));
    response.on_hover_text(crate::settings::keys(&format!(
        "{name}: hue {:.0}, saturation {:.0}. Shift keeps the hue, Ctrl the saturation; \
         double-click resets.",
        w.hue, w.saturation
    )));
}

pub(super) fn show(s: &mut Session, ui: &mut Ui) {
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut s.side.wheel, 4, "All");
        for (i, n) in NAMES.into_iter().enumerate() {
            ui.selectable_value(&mut s.side.wheel, i, n);
        }
    });
    let which = s.side.wheel;
    let wide = ui.available_width();
    let g = &mut s.now().grading;
    if which == 4 {
        let side = ((wide - 12.0) / 2.0).min(130.0);
        egui::Grid::new("camera-raw-wheels")
            .num_columns(2)
            .show(ui, |ui| {
                for (i, name) in NAMES.into_iter().enumerate() {
                    ui.vertical(|ui| {
                        ui.small(name);
                        wheel(ui, name, &mut g.wheels[i], side);
                        ui.spacing_mut().slider_width = side - 50.0;
                        let l = &mut g.wheels[i].luminance;
                        let slider = crate::widgets::Slider::new(l, -100.0..=100.0).max_decimals(0);
                        ui.add(slider).on_hover_text(format!("{} luminance", name));
                    });
                    if i % 2 == 1 {
                        ui.end_row();
                    }
                }
            });
    } else {
        let w = &mut g.wheels[which];
        ui.vertical_centered(|ui| wheel(ui, NAMES[which], w, wide.min(210.0)));
        row(ui, "Hue", &mut w.hue, (0.0, 360.0), 0.0, None);
        row(ui, "Saturation", &mut w.saturation, (0.0, 100.0), 0.0, None);
        row(
            ui,
            "Luminance",
            &mut w.luminance,
            (-100.0, 100.0),
            0.0,
            None,
        );
    }
    row(ui, "Blending", &mut g.blending, (0.0, 100.0), 50.0, None);
    row(ui, "Balance", &mut g.balance, (-100.0, 100.0), 0.0, None);
    part(ui, "COLOR TABLES (LUT)");
    let mut gone = None;
    for (i, l) in g.luts.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            if ui.small_button("×").on_hover_text("Remove").clicked() {
                gone = Some(i);
            }
            ui.add(egui::Label::new(&l.table.name).truncate());
        });
        row(ui, "Amount", &mut l.amount, (0.0, 100.0), 100.0, None);
    }
    if let Some(i) = gone {
        g.luts.remove(i);
    }
    if g.luts.len() < TABLES && ui.button("Load Table…").clicked() {
        s.side.load = true;
    }
    if !s.side.note.is_empty() {
        ui.colored_label(theme::accent(), &s.side.note);
    }
}

/// Answers the button for a table with the file dialog.
pub(super) fn load(app: &mut PhotogonApp) {
    let Some(s) = app.develop.as_mut() else {
        return;
    };
    if !std::mem::take(&mut s.side.load) {
        return;
    }
    let Some(path) = app.picker.open_lookup(None) else {
        return;
    };
    match Lookup::load(&path) {
        Ok(table) => {
            s.side.note.clear();
            s.now().grading.luts.push(Lut {
                table,
                amount: 100.0,
            });
        }
        Err(why) => s.side.note = format!("Could not use that file: {why}"),
    }
}
