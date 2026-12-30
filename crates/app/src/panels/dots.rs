//! A row of colored dots to choose a channel or a range of colors by.

use egui::{Color32, Rect, Role, Sense, Stroke, Ui, WidgetInfo, pos2, vec2};

use crate::theme;

const SIDE: f32 = 20.0;
const RADIUS: f32 = 6.0;

/// What a dot looks like.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ink {
    /// All colors at once.
    All,
    One(Color32),
}

const fn one(r: u8, g: u8, b: u8) -> Ink {
    Ink::One(Color32::from_rgb(r, g, b))
}

/// The dot of a channel or of a range, by its name.
pub fn ink(name: &str) -> Ink {
    match name {
        "Red" | "Reds" => one(236, 64, 60),
        "Yellow" | "Yellows" => one(240, 208, 48),
        "Green" | "Greens" => one(64, 190, 84),
        "Cyan" | "Cyans" => one(56, 196, 222),
        "Blue" | "Blues" => one(66, 112, 246),
        "Magenta" | "Magentas" => one(224, 76, 200),
        "Black" | "Blacks" => one(16, 16, 16),
        "Whites" => one(255, 255, 255),
        "Neutrals" | "Lightness" | "Gray" => one(140, 140, 140),
        // Lab: from green to magenta, and from blue to yellow.
        "a" => one(206, 92, 160),
        "b" => one(222, 190, 70),
        _ => Ink::All,
    }
}

/// The color a channel's graph is drawn in, if it has one.
pub fn color(name: &str) -> Option<Color32> {
    match ink(name) {
        Ink::One(c) => Some(c),
        Ink::All => None,
    }
}

/// Three thirds of a disc in red, green and blue round a light middle.
fn wheel(ui: &Ui, at: egui::Pos2) {
    let painter = ui.painter();
    let third = std::f32::consts::TAU / 3.0;
    for (i, name) in ["Red", "Green", "Blue"].iter().enumerate() {
        let Some(c) = color(name) else { continue };
        let from = i as f32 * third - std::f32::consts::FRAC_PI_2;
        let mut points = vec![at];
        points.extend((0..=8).map(|k| {
            let a = from + third * k as f32 / 8.0;
            at + vec2(a.cos(), a.sin()) * RADIUS
        }));
        painter.add(egui::Shape::convex_polygon(points, c, Stroke::NONE));
    }
    painter.circle_filled(at, RADIUS * 0.42, Color32::from_gray(235));
}

fn dot(ui: &mut Ui, group: &str, name: &str, on: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(SIDE, SIDE), Sense::click());
    let enabled = ui.is_enabled();
    let label = format!("{group}: {name}");
    response.widget_info(|| WidgetInfo::selected(Role::RadioButton, enabled, on, &label));
    let at = rect.center();
    match ink(name) {
        Ink::All => wheel(ui, at),
        Ink::One(c) => {
            let edge = Stroke::new(1.0, theme::edge());
            ui.painter().circle(at, RADIUS, c, edge);
        }
    }
    if on {
        let ring = Stroke::new(1.8, theme::text_strong());
        ui.painter().circle_stroke(at, RADIUS + 2.6, ring);
    } else if response.hovered() {
        let ring = Stroke::new(1.2, theme::text_dim());
        ui.painter().circle_stroke(at, RADIUS + 2.6, ring);
    }
    response.on_hover_text(name).clicked()
}

/// One dot for each name from `first` on. True when another was chosen.
pub fn row(ui: &mut Ui, group: &str, names: &[&str], first: usize, at: &mut usize) -> bool {
    let before = *at;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        for (i, name) in names.iter().enumerate().skip(first) {
            if dot(ui, group, name, *at == i) {
                *at = i;
            }
        }
    });
    *at != before
}

/// A graph's background in a color channel: the color of the channel where
/// the curve adds it, and its opposite where the curve takes it away.
pub fn tint(ui: &Ui, area: Rect, color: Color32) {
    let opposite = Color32::from_rgb(255 - color.r(), 255 - color.g(), 255 - color.b());
    let mut mesh = egui::Mesh::default();
    let strong = |c: Color32| c.gamma_multiply(0.42);
    let corners = [
        (area.left_top(), strong(color)),
        (area.right_top(), Color32::TRANSPARENT),
        (area.left_bottom(), Color32::TRANSPARENT),
        (area.right_bottom(), strong(opposite)),
    ];
    for (p, c) in corners {
        mesh.colored_vertex(pos2(p.x, p.y), c);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 2, 3);
    ui.painter().add(egui::Shape::mesh(mesh));
}

#[cfg(test)]
mod tests {
    use super::*;
    use photogon_core::mode::ColorMode;

    #[test]
    fn every_channel_of_a_color_picture_has_its_dot() {
        for mode in [ColorMode::Rgb, ColorMode::Cmyk, ColorMode::Lab] {
            let names = mode.channel_names();
            assert_eq!(ink(names[0]), Ink::All, "{names:?}");
            for name in &names[1..] {
                assert_ne!(ink(name), Ink::All, "{name}");
            }
        }
    }
}
