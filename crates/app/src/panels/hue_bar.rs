//! Hue/Saturation's two bars of colors, before above after, and under them the
//! limits of the chosen range: pull a mark, or the part between two of them.

use egui::{Color32, Mesh, Pos2, Rect, Sense, Shape, Stroke, Ui, pos2, vec2};
use photogon_core::adjust::hue_limits::{moved, turned};
use photogon_core::adjust::hue_sat::Limits;
use photogon_core::color::hsl_to_rgb;

use crate::theme;

const BAR: f32 = 11.0;
/// Between the two bars.
const GAP: f32 = 2.0;
/// The strip with the marks.
const MARKS: f32 = 18.0;

/// A strip of all hues; the middle of it is hue `middle`, in degrees.
fn rainbow(ui: &Ui, area: Rect, middle: f32, saturation: f32, lightness: f32) {
    const STEPS: u32 = 48;
    let mut mesh = Mesh::default();
    for i in 0..=STEPS {
        let t = i as f32 / STEPS as f32;
        let hue = (middle - 180.0 + t * 360.0).rem_euclid(360.0) / 360.0;
        let (r, g, b) = hsl_to_rgb(hue, saturation, lightness);
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
        let color = Color32::from_rgb(byte(r), byte(g), byte(b));
        let x = area.left() + t * area.width();
        mesh.colored_vertex(pos2(x, area.top()), color);
        mesh.colored_vertex(pos2(x, area.bottom()), color);
        if i > 0 {
            let at = i * 2;
            mesh.add_triangle(at - 2, at - 1, at);
            mesh.add_triangle(at - 1, at, at + 1);
        }
    }
    ui.painter().add(Shape::mesh(mesh));
}

/// What of the range the pointer took hold of.
#[derive(Clone, Copy, PartialEq)]
enum Part {
    Limit(usize),
    All,
}

fn part_at(x: f32, marks: [f32; 4]) -> Option<Part> {
    let near = (0..4)
        .map(|i| (i, (marks[i] - x).abs()))
        .min_by(|a, b| a.1.total_cmp(&b.1))?;
    if near.1 <= 8.0 {
        return Some(Part::Limit(near.0));
    }
    (marks[0]..=marks[3]).contains(&x).then_some(Part::All)
}

/// Draws the bars. `after` is what the sliders make of a pure color: the turn
/// in degrees and the shifts of saturation and lightness, -1 to 1.
pub fn show(ui: &mut Ui, limits: Option<&mut Limits>, after: [f32; 3]) {
    let width = ui.available_width().min(320.0);
    let height = if limits.is_some() {
        2.0 * BAR + GAP + MARKS
    } else {
        2.0 * BAR + GAP
    };
    let (area, response) = ui.allocate_exact_size(vec2(width, height), Sense::drag());
    let key = response.id.with("held");
    let middle = match &limits {
        // While a mark is pulled the bars stay where they are.
        Some(l) => {
            let held = ui.data(|d| d.get_temp::<(Part, f32, f32)>(key));
            let inner = f32::from((l[2] - l[1]).rem_euclid(360)) / 2.0;
            held.map_or((f32::from(l[1]) + inner).rem_euclid(360.0), |h| h.2)
        }
        None => 180.0,
    };
    let top = Rect::from_min_size(area.min, vec2(width, BAR));
    let bottom = top.translate(vec2(0.0, BAR + GAP));
    rainbow(ui, top, middle, 1.0, 0.5);
    let light = 0.5 + after[2] * 0.5;
    rainbow(
        ui,
        bottom,
        middle + after[0],
        (1.0 + after[1]).min(1.0),
        light,
    );
    let Some(limits) = limits else {
        return;
    };
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, "Color range"));
    let place = |hue: i16| {
        let t = (f32::from(hue) - middle + 180.0).rem_euclid(360.0) / 360.0;
        area.left() + t * width
    };
    let marks = limits.map(place);
    let (high, low) = (bottom.bottom() + 3.0, area.bottom());
    let paint = ui.painter();
    let soft = theme::text().gamma_multiply(0.16);
    let quad = |a: f32, b: f32, color| {
        let r = Rect::from_min_max(pos2(a.min(b), high), pos2(a.max(b), low));
        paint.rect_filled(r, 0.0, color);
    };
    if marks.is_sorted() {
        quad(marks[0], marks[1], soft);
        quad(marks[1], marks[2], theme::text().gamma_multiply(0.42));
        quad(marks[2], marks[3], soft);
    }
    let held = response.interact_pointer_pos().or(response.hover_pos());
    for (i, x) in marks.into_iter().enumerate() {
        let near = held.is_some_and(|p| (p.x - x).abs() <= 8.0);
        let ink = if near {
            theme::text_strong()
        } else {
            theme::text()
        };
        if i == 1 || i == 2 {
            let bar = Rect::from_min_max(pos2(x - 2.5, high), pos2(x + 2.5, low));
            paint.rect_filled(bar, 2.0, ink);
        } else {
            let points: Vec<Pos2> = vec![pos2(x, high), pos2(x + 6.0, low), pos2(x - 6.0, low)];
            paint.add(Shape::convex_polygon(points, ink, Stroke::NONE));
        }
    }
    let Some(at) = response.interact_pointer_pos() else {
        ui.data_mut(|d| d.remove::<(Part, f32, f32)>(key));
        return;
    };
    let hue = (at.x - area.left()) / width * 360.0;
    if ui.input(|i| i.pointer.primary_pressed())
        && let Some(part) = part_at(at.x, marks)
    {
        ui.data_mut(|d| d.insert_temp(key, (part, hue, middle)));
    }
    if let Some((part, from, middle)) = ui.data(|d| d.get_temp::<(Part, f32, f32)>(key)) {
        let by = (hue - from).round();
        if by != 0.0 {
            *limits = match part {
                Part::Limit(i) => moved(*limits, i, by as i16),
                Part::All => turned(*limits, by as i16),
            };
            ui.data_mut(|d| d.insert_temp(key, (part, from + by, middle)));
        }
    }
}
