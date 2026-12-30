//! The masks as they are drawn over the picture.

use egui::{Color32, Painter, Pos2, Shape as Drawn, Stroke as Pen, pos2};
use photogon_core::develop::{Place, Shape, Warp};

use super::mask_shape::{handles, out, pin};
use super::masks::MaskWork;
use super::session::Session;
use crate::canvas::view::View;
use crate::theme;
use crate::tools::overlay;

struct Eyes<'a> {
    warp: &'a Warp,
    view: View,
}

impl Eyes<'_> {
    fn on(&self, p: Place) -> Pos2 {
        let (x, y) = self.warp.output(p);
        self.view.to_screen(pos2(x, y))
    }
}

pub(super) fn draw(s: &Session, painter: &Painter, view: View, at: Option<Pos2>) {
    let Some(warp) = s.warp() else {
        return;
    };
    let eyes = Eyes { warp: &warp, view };
    let work: &MaskWork = &s.mask;
    for (i, m) in s.photo().now.masks.iter().enumerate() {
        let Some(p) = pin(m) else {
            continue;
        };
        let on = eyes.on(p);
        let mine = work.at == Some(i);
        painter.circle_filled(on, 5.5, Color32::from_black_alpha(170));
        let color = if mine {
            theme::accent()
        } else {
            Color32::WHITE
        };
        painter.circle_filled(on, 3.5, color);
    }
    if let Some(shape) = s.part_shape() {
        shaped(painter, &eyes, shape);
    }
    let brush = matches!(s.part_shape(), Some(Shape::Brush(_))) && work.adding.is_none();
    if let (true, Some(at)) = (brush, at) {
        let r = (work.size / 2.0 * view.scale()).max(2.0);
        painter.circle_stroke(at, r, Pen::new(2.5, Color32::from_black_alpha(160)));
        painter.circle_stroke(at, r, Pen::new(1.0, Color32::WHITE));
        let hard = r * (1.0 - work.feather / 100.0);
        if hard > 3.0 && work.feather > 0.0 {
            painter.circle_stroke(at, hard, Pen::new(1.0, Color32::from_white_alpha(110)));
        }
        painter.hline(at.x - 4.0..=at.x + 4.0, at.y, (1.0, Color32::WHITE));
        if !work.erase {
            painter.vline(at.x, at.y - 4.0..=at.y + 4.0, (1.0, Color32::WHITE));
        }
    }
}

fn shaped(painter: &Painter, eyes: &Eyes, shape: &Shape) {
    let size = eyes.warp.from;
    let long = size.0.max(size.1);
    match shape {
        Shape::Linear { from, to } => {
            // Lines across the way it runs: full, half and nothing.
            let (dx, dy) = ((to[0] - from[0]) * size.0, (to[1] - from[1]) * size.1);
            let far = dx.hypot(dy).max(1e-3);
            let side = (-dy / far * long * 0.6, dx / far * long * 0.6);
            for (t, pale) in [(0.0, 230), (0.5, 120), (1.0, 230)] {
                let c = [
                    from[0] + (to[0] - from[0]) * t,
                    from[1] + (to[1] - from[1]) * t,
                ];
                let a = [c[0] - side.0 / size.0, c[1] - side.1 / size.1];
                let b = [c[0] + side.0 / size.0, c[1] + side.1 / size.1];
                let line = [eyes.on(a), eyes.on(b)];
                painter.line_segment(line, Pen::new(3.0, Color32::from_black_alpha(90)));
                painter.line_segment(line, Pen::new(1.0, Color32::from_white_alpha(pale)));
            }
        }
        Shape::Radial {
            center,
            radii,
            angle,
            ..
        } => {
            let ring: Vec<Pos2> = (0..=64)
                .map(|i| {
                    let (sin, cos) = (i as f32 / 64.0 * std::f32::consts::TAU).sin_cos();
                    let v = (cos * radii[0] * long, sin * radii[1] * long);
                    eyes.on(out(*center, v, *angle, size))
                })
                .collect();
            let dark = Pen::new(3.0, Color32::from_black_alpha(110));
            painter.add(Drawn::line(ring.clone(), dark));
            painter.add(Drawn::line(ring, Pen::new(1.0, Color32::WHITE)));
        }
        _ => {}
    }
    for h in handles(shape, size) {
        overlay::handle(painter, eyes.on(h));
    }
}
