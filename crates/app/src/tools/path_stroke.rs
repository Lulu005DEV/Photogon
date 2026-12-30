//! Stroking a path with a brush, or with a plain line.

use photogon_core::doc::{PenPath, StrokeStyle};
use photogon_core::paint::{BrushSettings, Stroke, StrokeKit, StrokeMode};
use photogon_core::vector::path_ops::outline;
use photogon_core::vector::pen as ops;

use super::path_actions::{NEEDS_PIXELS, StrokeWith, current};
use crate::app::PhotogonApp;

/// The points along each piece of a path, a pixel or so apart.
pub(super) fn walked(path: &PenPath) -> Vec<Vec<(f32, f32)>> {
    let Some(line) = outline(path) else {
        return Vec::new();
    };
    let mut pieces: Vec<Vec<(f32, f32)>> = Vec::new();
    let bez = photogon_core::vector::bez_of_path(&line);
    kurbo::flatten(bez.elements().iter().copied(), 0.1, |el| {
        let at = |p: kurbo::Point| (p.x as f32, p.y as f32);
        match el {
            kurbo::PathEl::MoveTo(p) => pieces.push(vec![at(p)]),
            kurbo::PathEl::LineTo(p) => {
                if let Some(last) = pieces.last_mut() {
                    last.push(at(p));
                }
            }
            kurbo::PathEl::ClosePath => {
                if let Some(last) = pieces.last_mut()
                    && let Some(&first) = last.first()
                {
                    last.push(first);
                }
            }
            _ => {}
        }
    });
    pieces.retain(|p| p.len() > 1);
    pieces
}

pub(super) fn length(piece: &[(f32, f32)]) -> f32 {
    let step = |w: &[(f32, f32)]| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1);
    piece.windows(2).map(step).sum()
}

/// Strokes the path on the active layer.
pub fn stroke(app: &mut PhotogonApp, with: StrokeWith, pressure: bool) {
    let Some(path) = current(app) else {
        return;
    };
    let o = &app.tools.options;
    let (color, width) = (app.foreground, o.path_width);
    let (brush, mode): (BrushSettings, _) = match with {
        StrokeWith::Pencil => (o.pencil, StrokeMode::Paint(color)),
        StrokeWith::Eraser => (o.eraser, StrokeMode::Erase),
        _ => (o.brush, StrokeMode::Paint(color)),
    };
    let kit = StrokeKit {
        images: app.tools.images.clone(),
        background: app.background,
        ..StrokeKit::default()
    };
    let Some(tab) = app.tab_mut() else {
        return;
    };
    let done = tab.edit("Stroke Path", |doc| {
        let Some(id) = doc.active else {
            return false;
        };
        if with == StrokeWith::Line {
            let style = StrokeStyle::solid(color, width);
            return ops::stroke(doc, id, &path, style, 1.0);
        }
        let mut any = false;
        for piece in walked(&path) {
            let whole = length(&piece).max(1.0);
            // Rises over the first third and falls over the last.
            let press = |along: f32| {
                let t = (along / whole).clamp(0.0, 1.0);
                if pressure {
                    (t.min(1.0 - t) * 3.0).clamp(0.02, 1.0)
                } else {
                    1.0
                }
            };
            let kit = StrokeKit {
                pressure: press(0.0),
                ..kit.clone()
            };
            let Some(mut s) = Stroke::begin_with(doc, id, mode.clone(), brush, kit, piece[0])
            else {
                return false;
            };
            let mut along = 0.0;
            for w in piece.windows(2) {
                let (dx, dy) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
                let far = dx.hypot(dy);
                let steps = (far / 4.0).ceil().max(1.0) as u32;
                for i in 1..=steps {
                    let t = i as f32 / steps as f32;
                    let at = (w[0].0 + dx * t, w[0].1 + dy * t);
                    s.line_to_pressed(doc, at, press(along + far * t));
                }
                along += far;
            }
            s.finish(doc);
            any = true;
        }
        any
    });
    if !done {
        app.status = NEEDS_PIXELS.into();
    }
}
