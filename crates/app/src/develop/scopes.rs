//! The histogram and the vectorscope over the panels, with the marks for
//! clipping and the color under the pointer.

use egui::{
    Color32, ColorImage, Context, Mesh, Rect, Sense, Stroke, TextureHandle, TextureOptions,
};
use egui::{Ui, pos2, vec2};
use photogon_core::develop::scopes::{Levels, SIDE, clipped, place};

use super::session::Session;
use crate::theme;

#[derive(Default)]
pub struct Scopes {
    pub levels: Option<Levels>,
    vectors: Option<TextureHandle>,
}

impl Scopes {
    pub(super) fn put(&mut self, ctx: &Context, levels: Levels, vectors: &[u32]) {
        self.levels = Some(levels);
        let most = vectors.iter().copied().max().unwrap_or(1).max(1) as f32;
        let pixels = vectors.iter().enumerate().map(|(i, n)| {
            if *n == 0 {
                return Color32::TRANSPARENT;
            }
            let at = |v: usize| (v as f32 + 0.5) / SIDE as f32 * 2.0 - 1.0;
            let (x, y) = (at(i % SIDE), -at(i / SIDE));
            // The color of the place itself, at a middle brightness.
            let c = [
                0.6 + x * 0.6,
                0.6 - x * 0.3 + y * 0.5,
                0.6 - x * 0.3 - y * 0.5,
            ];
            let [r, g, b] = c.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8);
            let a = 0.45 + 0.55 * (*n as f32 / most).powf(0.25);
            Color32::from_rgba_unmultiplied(r, g, b, (a * 255.0) as u8)
        });
        let image = ColorImage::new([SIDE, SIDE], pixels.collect());
        match &mut self.vectors {
            Some(t) => t.set(image, TextureOptions::LINEAR),
            None => self.vectors = Some(ctx.load_texture("vectors", image, TextureOptions::LINEAR)),
        }
    }
}

const HIGH: f32 = 116.0;

pub(super) fn show(s: &mut Session, ui: &mut Ui) {
    let wide = ui.available_width();
    let (area, response) = ui.allocate_exact_size(vec2(wide, HIGH), Sense::click());
    let name = if s.vectors {
        "Vectorscope"
    } else {
        "Histogram"
    };
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, name));
    ui.painter().rect_filled(area, 3.0, theme::surround());
    if s.vectors {
        vectors(s, ui, area);
    } else {
        histogram(s, ui, area);
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let colors = [
            ("R", Color32::from_rgb(235, 105, 100)),
            ("G", Color32::from_rgb(110, 200, 110)),
            ("B", Color32::from_rgb(115, 150, 245)),
        ];
        for (i, (n, color)) in colors.into_iter().enumerate() {
            let v = s.under.map_or("–".into(), |c| {
                format!("{:.0}", c[i].clamp(0.0, 1.0) * 255.0)
            });
            let text = egui::RichText::new(format!("{n} {v}"))
                .size(11.0)
                .color(color);
            ui.add_sized([38.0, 14.0], egui::Label::new(text));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.selectable_value(&mut s.vectors, true, "Vectorscope");
            ui.selectable_value(&mut s.vectors, false, "Histogram");
        });
    });
}

fn histogram(s: &mut Session, ui: &mut Ui, area: Rect) {
    let Some(l) = s.scopes.levels else {
        return;
    };
    let graph = area.shrink2(vec2(4.0, 3.0));
    // The top is what most of the levels stay below, so that one peak at an
    // end does not flatten the rest.
    let mut all: Vec<u32> = l.iter().flat_map(|c| c[2..254].iter().copied()).collect();
    all.sort_unstable();
    let top = (all[all.len() * 995 / 1000].max(1) as f32) * 1.08;
    let painter = ui.painter_at(graph);
    let colors = [[210, 60, 55], [60, 165, 70], [60, 95, 225]];
    let at = |i: usize, n: u32| {
        let x = graph.min.x + i as f32 / 255.0 * graph.width();
        pos2(x, graph.max.y - (n as f32 / top).min(1.0) * graph.height())
    };
    let fill = |of: &dyn Fn(usize) -> u32, color: Color32| {
        let mut mesh = Mesh::default();
        for i in 0..256 {
            let p = at(i, of(i));
            mesh.colored_vertex(p, color);
            mesh.colored_vertex(pos2(p.x, graph.max.y), color);
            if i > 0 {
                let k = 2 * i as u32;
                mesh.add_triangle(k - 2, k - 1, k);
                mesh.add_triangle(k - 1, k, k + 1);
            }
        }
        painter.add(mesh);
    };
    for (c, [r, g, b]) in l.iter().zip(colors) {
        fill(&|i| c[i], Color32::from_rgb(r, g, b).gamma_multiply(0.75));
    }
    // Where two meet, and where all three do.
    for (a, b, color) in [
        (0, 1, [190, 175, 60]),
        (0, 2, [185, 80, 190]),
        (1, 2, [70, 175, 190]),
    ] {
        let [r, g, bl] = color;
        fill(
            &|i| l[a][i].min(l[b][i]),
            Color32::from_rgb(r, g, bl).gamma_multiply(0.8),
        );
    }
    fill(
        &|i| l[0][i].min(l[1][i]).min(l[2][i]),
        Color32::from_gray(165),
    );
    let (low, high) = clipped(&l);
    let what = [
        ("Shadow clipping (U)", low, area.left_top()),
        (
            "Highlight clipping (O)",
            high,
            area.right_top() - vec2(16.0, 0.0),
        ),
    ];
    for (i, (name, on, at)) in what.into_iter().enumerate() {
        let rect = Rect::from_min_size(at, vec2(16.0, 14.0));
        let r = ui.interact(rect, ui.scope_id().with(name), Sense::click());
        let pressed = s.clips[i];
        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, pressed, name));
        if r.clicked() {
            s.clips[i] = !s.clips[i];
        }
        let channel = |k: usize| if on[k] { 235 } else { 45 };
        let color = Color32::from_rgb(channel(0), channel(1), channel(2));
        let c = rect.center();
        let tri = vec![c + vec2(-4.5, 3.5), c + vec2(4.5, 3.5), c + vec2(0.0, -4.0)];
        let edge = if pressed || r.hovered() {
            Stroke::new(1.5, Color32::WHITE)
        } else {
            Stroke::new(1.0, theme::edge())
        };
        ui.painter()
            .add(egui::Shape::convex_polygon(tri, color, edge));
        r.on_hover_text(name);
    }
}

fn vectors(s: &Session, ui: &Ui, area: Rect) {
    let round = Rect::from_center_size(area.center(), vec2(HIGH - 6.0, HIGH - 6.0));
    let p = ui.painter_at(area);
    let (c, r) = (round.center(), round.width() / 2.0);
    let grid = Stroke::new(1.0, theme::border());
    p.circle_stroke(c, r, grid);
    p.circle_stroke(c, r / 2.0, grid);
    p.hline(c.x - r..=c.x + r, c.y, grid);
    p.vline(c.x, c.y - r..=c.y + r, grid);
    let marks = [
        [1.0, 0.0, 0.0],
        [1.0, 1.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 1.0, 1.0],
        [0.0, 0.0, 1.0],
        [1.0, 0.0, 1.0],
    ];
    for m in marks {
        let [x, y] = place(m);
        let color = Color32::from_rgb(
            (m[0] * 200.0) as u8 + 40,
            (m[1] * 200.0) as u8 + 40,
            (m[2] * 200.0) as u8 + 40,
        );
        p.circle_stroke(c + vec2(x, -y) * r * 0.94, 3.0, Stroke::new(1.5, color));
    }
    if let Some(t) = &s.scopes.vectors {
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        p.image(t.id(), round, uv, Color32::WHITE);
    }
}
