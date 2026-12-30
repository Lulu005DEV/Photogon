//! What the parts of an icon become on the screen.

use super::smooth::{circle, drop, lens, pill, rounded, smooth};
use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};

type Points = &'static [(f32, f32)];

/// One part of an icon, on a grid of 24 by 24.
#[derive(Clone, Copy)]
pub enum Prim {
    /// Straight lines from point to point.
    Line(Points),
    /// The same, closed.
    Loop(Points),
    /// The same, closed and dashed.
    Dashes(Points),
    /// Filled, with straight sides. Must be convex.
    Solid(Points),
    /// A smooth line through the points.
    Curve(Points),
    /// The same, closed.
    Blob(Points),
    /// The same, closed and filled.
    Disc(Points),
    /// A circle: center x, center y, radius.
    Ring(f32, f32, f32),
    DashRing(f32, f32, f32),
    /// Filled circle.
    Dot(f32, f32, f32),
    /// Half of a filled circle, the right half or the left.
    Half(f32, f32, f32, bool),
    /// A drop with its tip up: the middle and radius of its round part.
    Drop(f32, f32, f32),
    /// An eye: middle, half its width, half its height.
    Lens(f32, f32, f32, f32),
    /// A line with a width, drawn as its outline: the ends and the radius.
    Pill(Points, f32),
}

/// The weight of every line, on the grid.
const WEIGHT: f32 = 1.6;
/// How far corners are rounded, on the grid.
const CORNER: f32 = 1.4;
struct Pen<'a> {
    painter: &'a Painter,
    origin: Pos2,
    scale: f32,
    stroke: Stroke,
}

impl Pen<'_> {
    /// Points on the screen. No two in a row are the same, because a line
    /// between them would have no direction.
    fn screen(&self, points: &[Pos2]) -> Vec<Pos2> {
        let mut out: Vec<Pos2> = Vec::with_capacity(points.len());
        for p in points {
            let p = self.origin + p.to_vec2() * self.scale;
            if out.last().is_none_or(|q| q.distance(p) > 0.05) {
                out.push(p);
            }
        }
        out
    }

    /// A line with round ends.
    fn open(&self, points: &[Pos2]) {
        let points = self.screen(points);
        for end in [points.first(), points.last()].into_iter().flatten() {
            let r = self.stroke.width * 0.5;
            self.painter.circle_filled(*end, r, self.stroke.color);
        }
        self.painter.add(Shape::line(points, self.stroke));
    }

    fn closed(&self, points: &[Pos2]) {
        let mut points = self.screen(points);
        if points.len() > 1 && points[0].distance(points[points.len() - 1]) < 0.05 {
            points.pop();
        }
        self.painter.add(Shape::closed_line(points, self.stroke));
    }

    fn dashed(&self, points: &[Pos2]) {
        let mut points = self.screen(points);
        points.extend(points.first().copied());
        // A whole number of dashes goes round.
        let around: f32 = points.windows(2).map(|w| w[0].distance(w[1])).sum();
        let step = around / (around / (5.0 * self.scale)).round().max(1.0);
        let (on, off) = (step * 0.6, step * 0.4);
        self.painter
            .extend(Shape::dashed_line(&points, self.stroke, on, off));
    }

    fn filled(&self, points: &[Pos2]) {
        let points = self.screen(points);
        self.painter.add(Shape::convex_polygon(
            points,
            self.stroke.color,
            Stroke::NONE,
        ));
    }

    fn draw(&self, prim: Prim) {
        let on = |p: Points| -> Vec<Pos2> { p.iter().map(|&(x, y)| pos2(x, y)).collect() };
        let grid = |x: f32, y: f32| self.origin + vec2(x, y) * self.scale;
        match prim {
            Prim::Line(p) => self.open(&rounded(&on(p), false, 1.0)),
            Prim::Loop(p) => self.closed(&rounded(&on(p), true, CORNER)),
            Prim::Dashes(p) => self.dashed(&rounded(&on(p), true, CORNER)),
            Prim::Solid(p) => self.filled(&rounded(&on(p), true, 0.8)),
            Prim::Curve(p) => self.open(&smooth(&on(p), false)),
            Prim::Blob(p) => self.closed(&smooth(&on(p), true)),
            Prim::Disc(p) => self.filled(&smooth(&on(p), true)),
            Prim::Ring(x, y, r) => {
                self.painter
                    .circle_stroke(grid(x, y), r * self.scale, self.stroke);
            }
            Prim::DashRing(x, y, r) => self.dashed(&circle(pos2(x, y), r, 0.0, 1.0)),
            Prim::Dot(x, y, r) => {
                self.painter
                    .circle_filled(grid(x, y), r * self.scale, self.stroke.color);
            }
            Prim::Half(x, y, r, right) => {
                let from = if right { -0.25 } else { 0.25 };
                self.filled(&circle(pos2(x, y), r, from, 0.5));
            }
            Prim::Drop(x, y, r) => self.closed(&drop(pos2(x, y), r)),
            Prim::Lens(x, y, w, h) => self.closed(&lens(pos2(x, y), w, h)),
            Prim::Pill(p, r) => {
                if let [a, b] = on(p)[..] {
                    self.closed(&pill(a, b, r));
                }
            }
        }
    }
}

pub fn paint_prims(painter: &Painter, rect: Rect, prims: &[Prim], color: Color32) {
    let scale = rect.width().min(rect.height()) / 24.0;
    let pen = Pen {
        painter,
        origin: rect.center() - vec2(12.0, 12.0) * scale,
        scale,
        stroke: Stroke::new((WEIGHT * scale).max(1.1), color),
    };
    for prim in prims {
        pen.draw(*prim);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icons::Icon;

    /// Everything stays on its grid: no part of any icon runs away.
    #[test]
    fn every_icon_stays_in_its_square() {
        let ctx = egui::Context::default();
        let rect = Rect::from_min_size(pos2(100.0, 100.0), vec2(48.0, 48.0));
        let whole = Rect::from_min_size(Pos2::ZERO, vec2(400.0, 400.0));
        for &icon in Icon::ALL {
            let layer = egui::LayerId::background();
            let painter = Painter::new(ctx.clone(), layer, whole);
            paint_prims(&painter, rect, icon.prims(), Color32::WHITE);
            painter.for_each_shape(|s| {
                let mut mesh = egui::epaint::Mesh::default();
                let options = egui::epaint::TessellationOptions::default();
                let mut t = egui::epaint::Tessellator::new(1.0, options, [1, 1], Vec::new());
                t.tessellate_shape(s.shape.clone(), &mut mesh);
                let area = rect.expand(4.0);
                let out = mesh.vertices.iter().find(|v| !area.contains(v.pos));
                assert!(out.is_none(), "{icon:?}: {out:?}");
            });
            ctx.graphics_mut(|g| *g = Default::default());
        }
    }
}
