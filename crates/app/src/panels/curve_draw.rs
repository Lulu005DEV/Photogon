//! How the curve graph is drawn.

use egui::{Color32, Mesh, Pos2, Rect, Shape, Stroke, Ui, pos2, vec2};
use photogon_core::adjust::curve_drawn::is_drawn;
use photogon_core::adjust::spline;

use super::dots;
use crate::theme;

/// Bars for a histogram filling `area`, in the color of a channel or in gray.
pub fn bars(ui: &Ui, area: Rect, counts: &[u32; 256], color: Option<Color32>) {
    let gray = theme::text().gamma_multiply(0.22);
    let ink = color.map_or(gray, |c| c.gamma_multiply(0.55));
    // Square roots keep small counts visible beside tall peaks.
    let top = f32::sqrt(counts.iter().copied().max().unwrap_or(1).max(1) as f32);
    let mut mesh = Mesh::default();
    for (i, &n) in counts.iter().enumerate() {
        let x = |i: usize| area.left() + i as f32 / 256.0 * area.width();
        let height = (n as f32).sqrt() / top * area.height();
        let (from, to) = (
            pos2(x(i), area.bottom() - height),
            pos2(x(i + 1), area.bottom()),
        );
        mesh.add_colored_rect(Rect::from_min_max(from, to), ink);
    }
    ui.painter().add(Shape::mesh(mesh));
}

/// Where levels lie on the graph.
#[derive(Clone, Copy)]
pub(super) struct Scale(pub Rect);

impl Scale {
    pub fn screen(self, (x, y): (u8, u8)) -> Pos2 {
        let t = vec2(f32::from(x), 255.0 - f32::from(y)) / 255.0;
        self.0.min + t * self.0.size()
    }

    pub fn value(self, p: Pos2) -> (u8, u8) {
        let t = (p - self.0.min) / self.0.size() * 255.0;
        let level = |v: f32| v.round().clamp(0.0, 255.0) as u8;
        (level(t.x), level(255.0 - t.y))
    }
}

/// The histogram, the tint of a channel and the grid.
pub(super) fn backdrop(ui: &Ui, area: Rect, counts: Option<&[u32; 256]>, color: Option<Color32>) {
    let painter = ui.painter();
    painter.rect_filled(area, theme::CORNER_SMALL, theme::surround());
    if let Some(c) = color {
        dots::tint(ui, area, c);
    }
    if let Some(counts) = counts {
        bars(ui, area, counts, None);
    }
    let grid = Stroke::new(1.0, theme::text().gamma_multiply(0.12));
    for i in 1..4 {
        let t = area.width() * i as f32 / 4.0;
        painter.vline(area.left() + t, area.y_range(), grid);
        painter.hline(area.x_range(), area.top() + t, grid);
    }
    painter.line_segment([area.left_bottom(), area.right_top()], grid);
}

pub(super) fn line(ui: &Ui, scale: Scale, points: &[(u8, u8)], stroke: Stroke) {
    let table = spline(points);
    let curve = |x: u8| scale.screen((x, table[usize::from(x)]));
    let line = (0..=255u8).map(curve).collect();
    ui.painter().add(Shape::line(line, stroke));
}

/// The curve in `ink` with its points, the chosen one filled, and a ring at
/// the tone under the pointer.
pub(super) fn draw(
    ui: &Ui,
    scale: Scale,
    points: &[(u8, u8)],
    (chosen, level): (Option<usize>, Option<u8>),
    ink: Color32,
) {
    line(ui, scale, points, Stroke::new(1.6, ink));
    let painter = ui.painter();
    let marks = if is_drawn(points) { &[] } else { points };
    for (i, &p) in marks.iter().enumerate() {
        let edge = Stroke::new(1.5, theme::text_strong());
        let fill = if chosen == Some(i) {
            theme::text_strong()
        } else {
            theme::surround()
        };
        painter.circle(scale.screen(p), 4.2, fill, edge);
    }
    if let Some(x) = level {
        let at = scale.screen((x, spline(points)[usize::from(x)]));
        painter.circle_stroke(at, 6.5, Stroke::new(1.5, theme::text()));
    }
}
