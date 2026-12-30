//! The animated outline around the selection.

use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, pos2};
use photogon_core::Plane;
use photogon_core::select::outline;

use super::view::View;

const DASH: f32 = 5.0;

/// Outline segments, recomputed only when the selection changes.
#[derive(Default)]
pub struct Ants {
    source: Option<Plane<u8>>,
    segments: Vec<[(i32, i32); 2]>,
}

impl Ants {
    pub fn update(&mut self, selection: Option<&Plane<u8>>) {
        let same = match (&self.source, selection) {
            (Some(a), Some(b)) => a.same_as(b),
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.segments = selection.map(outline).unwrap_or_default();
            self.source = selection.cloned();
        }
    }

    pub fn draw(&self, painter: &Painter, view: View) {
        if self.segments.is_empty() {
            return;
        }
        let time = painter.ctx().input(|i| i.time);
        let offset = (time * 12.0).rem_euclid(f64::from(DASH * 2.0)) as f32;
        let visible = painter.clip_rect().expand(2.0);
        let screen = |p: (i32, i32)| view.to_screen(pos2(p.0 as f32, p.1 as f32));
        let mut shapes = Vec::new();
        for [from, to] in &self.segments {
            let (a, b) = (screen(*from), screen(*to));
            if visible.intersects(Rect::from_two_pos(a, b)) {
                dashed(&mut shapes, a, b, offset);
            }
        }
        painter.extend(shapes);
        // Keep the ants marching.
        painter
            .ctx()
            .request_repaint_after(std::time::Duration::from_millis(100));
    }
}

/// Black and white dashes whose phase depends on screen position, so that
/// adjoining short segments still read as one moving line.
fn dashed(shapes: &mut Vec<Shape>, a: Pos2, b: Pos2, offset: f32) {
    shapes.push(Shape::line_segment(
        [a, b],
        Stroke::new(1.0, Color32::BLACK),
    ));
    let length = a.distance(b);
    if length <= 0.0 {
        return;
    }
    let step = (b - a) / length;
    let start = (a.x + a.y - offset).rem_euclid(DASH * 2.0);
    let mut t = -start;
    while t < length {
        let (from, to) = (t.max(0.0), (t + DASH).min(length));
        if to > from {
            let white = Stroke::new(1.0, Color32::WHITE);
            shapes.push(Shape::line_segment([a + step * from, a + step * to], white));
        }
        t += DASH * 2.0;
    }
}
