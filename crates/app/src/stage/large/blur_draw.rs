//! Drawing the pins of Blur Gallery over the picture.

use egui::{Color32, CursorIcon, Painter, Pos2, Shape, Stroke, pos2, vec2};
use photogon_core::filter::window::{Blurs, Iris, Large, Tilt, curve};

use super::Work;
use super::blur_pins::{Kind, Pin, RING, RING_MOST, axes, middles};
use crate::canvas::view::View;
use crate::stage::easel::Shown;
use crate::theme;

const DARK: Color32 = Color32::from_black_alpha(140);

fn line(painter: &Painter, points: Vec<Pos2>, width: f32) {
    painter.add(Shape::line(points.clone(), Stroke::new(width + 1.5, DARK)));
    painter.add(Shape::line(points, Stroke::new(width, Color32::WHITE)));
}

fn dashed(painter: &Painter, points: &[Pos2]) {
    painter.extend(Shape::dashed_line(points, Stroke::new(2.5, DARK), 6.0, 5.0));
    let white = Stroke::new(1.0, Color32::WHITE);
    painter.extend(Shape::dashed_line(points, white, 6.0, 5.0));
}

fn dot(painter: &Painter, at: Pos2, size: f32, fill: Color32) {
    painter.circle(at, size, fill, Stroke::new(1.0, DARK));
}

/// The outline an iris has, `out` times as large.
fn round(i: &Iris, out: f32, view: View) -> Vec<Pos2> {
    let n = 2.0 / (1.0 - 0.9 * i.square.clamp(0.0, 1.0));
    let (sin, cos) = i.angle.sin_cos();
    (0..=72)
        .map(|k| {
            let (s, c) = (k as f32 / 72.0 * std::f32::consts::TAU).sin_cos();
            let far = (c.abs().powf(n) + s.abs().powf(n)).powf(-1.0 / n) * out;
            let (u, v) = (c * far * i.radius.0, s * far * i.radius.1);
            view.to_screen(pos2(i.at.0 + u * cos - v * sin, i.at.1 + u * sin + v * cos))
        })
        .collect()
}

fn tilted(t: &Tilt, off: f32, view: View) -> [Pos2; 2] {
    let (sin, cos) = t.angle.sin_cos();
    let middle = pos2(t.at.0 - sin * off, t.at.1 + cos * off);
    let far = vec2(cos, sin) * 20_000.0;
    [middle - far, middle + far].map(|p| view.to_screen(p))
}

fn ring(painter: &Painter, at: Pos2, blur: f32) {
    let turn = (blur / RING_MOST).clamp(0.0, 1.0) * std::f32::consts::TAU;
    let on = |a: f32| at + vec2(a.sin(), -a.cos()) * RING;
    painter.circle_stroke(at, RING, Stroke::new(5.0, DARK));
    painter.circle_stroke(at, RING, Stroke::new(3.0, Color32::from_gray(150)));
    let n = (turn * 10.0).ceil().max(2.0);
    let arc = (0..=n as i32).map(|k| on(turn * k as f32 / n)).collect();
    painter.add(Shape::line(arc, Stroke::new(3.0, theme::mark())));
}

pub(super) fn draw(w: &Work, shown: &Shown) {
    let Large::BlurGallery(b) = &w.large else {
        return;
    };
    let (painter, view) = (&shown.painter, shown.view);
    if let Some(pick) = w.blur.pick {
        chosen(b, pick, painter, view);
    }
    if b.used.path {
        for (n, t) in b.paths.iter().enumerate() {
            let on = w.blur.pick
                == Some(Pin {
                    kind: Kind::Path,
                    at: n,
                });
            let points: Vec<Pos2> = curve(&t.points)
                .iter()
                .map(|p| view.to_screen(pos2(p.0, p.1)))
                .collect();
            if let [.., a, z] = points[..] {
                // An arrow shows which way things move.
                let way = (z - a).normalized() * 11.0;
                let side = vec2(-way.y, way.x) * 0.5;
                line(painter, vec![z - way + side, z, z - way - side], 1.5);
            }
            line(painter, points, if on { 2.0 } else { 1.0 });
            for p in &t.points {
                let fill = if on { theme::mark() } else { Color32::WHITE };
                dot(painter, view.to_screen(pos2(p.0, p.1)), 4.0, fill);
            }
        }
    }
    for (pin, at) in middles(b) {
        let at = view.to_screen(at);
        let on = w.blur.pick == Some(pin);
        let fill = if on { theme::mark() } else { Color32::WHITE };
        dot(painter, at, 5.0, fill);
        dot(painter, at, 1.5, Color32::BLACK);
    }
    if shown.over.is_some() {
        shown.response.ctx.set_cursor_icon(CursorIcon::Crosshair);
    }
}

fn chosen(b: &Blurs, pick: Pin, painter: &Painter, view: View) {
    let handles = |all: [Pos2; 5]| {
        for (k, p) in all.into_iter().enumerate() {
            let size = if k == 4 { 4.0 } else { 3.5 };
            dot(painter, view.to_screen(p), size, Color32::WHITE);
        }
    };
    let i = pick.at;
    match pick.kind {
        Kind::Field => {
            if let Some(f) = b.fields.get(i).filter(|_| b.used.field) {
                ring(painter, view.to_screen(pos2(f.at.0, f.at.1)), f.blur);
            }
        }
        Kind::Iris => {
            if let Some(iris) = b.irises.get(i).filter(|_| b.used.iris) {
                line(painter, round(iris, 1.0, view), 1.0);
                dashed(painter, &round(iris, iris.inner, view));
                handles(axes(iris.at, iris.radius, iris.angle, iris.inner));
                ring(
                    painter,
                    view.to_screen(pos2(iris.at.0, iris.at.1)),
                    iris.blur,
                );
            }
        }
        Kind::Tilt => {
            if let Some(t) = b.tilts.get(i).filter(|_| b.used.tilt) {
                for side in [-1.0, 1.0] {
                    line(painter, tilted(t, t.band * side, view).to_vec(), 1.0);
                    dashed(painter, &tilted(t, t.full * side, view));
                }
                ring(painter, view.to_screen(pos2(t.at.0, t.at.1)), t.blur);
            }
        }
        Kind::Spin => {
            if let Some(s) = b.spins.get(i).filter(|_| b.used.spin) {
                let as_iris = Iris {
                    at: s.at,
                    radius: s.radius,
                    angle: s.angle,
                    square: 0.0,
                    inner: s.inner,
                    blur: 0.0,
                };
                line(painter, round(&as_iris, 1.0, view), 1.0);
                dashed(painter, &round(&as_iris, s.inner, view));
                handles(axes(s.at, s.radius, s.angle, s.inner));
            }
        }
        Kind::Path => {}
    }
}
