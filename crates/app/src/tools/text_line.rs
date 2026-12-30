//! The handles of text on a line: where it starts, its middle and where it
//! stops, dragged with Path Selection.

use egui::{Color32, Painter, Pos2, Stroke, pos2, vec2};
use kurbo::Point;
use photogon_core::doc::TextSpec;
use photogon_core::text::TextLine;
use photogon_core::{Layer, LayerId, LayerKind};

use super::text::to_canvas;
use super::{Phase, Pointer, Tool, update_text};
use crate::app::PhotogonApp;
use crate::canvas::view::View;
use crate::theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Start,
    Middle,
    Stop,
}

/// A handle being dragged, and what was where when that began.
#[derive(Clone, Copy, Debug)]
pub struct Held {
    id: LayerId,
    end: End,
    span: [f32; 2],
    /// The part of the line the pointer was at.
    from: f32,
}

/// The least part of the line that text may fill.
const LEAST: f32 = 0.03;

/// The active text layer, if it runs along a line.
fn active(app: &PhotogonApp) -> Option<(&Layer, &TextSpec, TextLine)> {
    let layer = app.tab()?.doc.active_layer()?;
    let LayerKind::Text(spec) = &layer.props.kind else {
        return None;
    };
    Some((layer, spec, TextLine::of(spec)?))
}

fn span(spec: &TextSpec, line: &TextLine) -> [f32; 2] {
    match spec.dynamic() {
        Some(d) => d.span,
        None => {
            let start = spec.on_path.as_ref().map_or(0.0, |p| p.start);
            [start / line.total(), 1.0]
        }
    }
}

/// The handles there are, on the canvas. Text on a path that does not size
/// itself has only its start.
pub fn handles(app: &PhotogonApp) -> Vec<(End, Pos2, egui::Vec2)> {
    let Some((layer, spec, line)) = active(app) else {
        return Vec::new();
    };
    let [a, b] = span(spec, &line);
    let mut list = vec![(End::Start, a)];
    if spec.dynamic().is_some() {
        list.extend([(End::Middle, (a + b) / 2.0), (End::Stop, b)]);
    }
    let map = to_canvas(layer, spec);
    let place = |(end, part)| {
        let (p, way) = line.at(part);
        let (p, q) = (map * p, map * (p + way));
        let way = vec2((q.x - p.x) as f32, (q.y - p.y) as f32).normalized();
        (end, pos2(p.x as f32, p.y as f32), way)
    };
    list.into_iter().map(place).collect()
}

/// Takes hold of a handle, or goes on with one. True when it did.
pub fn pointer(app: &mut PhotogonApp, view: View, p: Pointer) -> bool {
    let at = pos2(p.x, p.y);
    let Some((layer, spec, line)) = active(app) else {
        return false;
    };
    let map = to_canvas(layer, spec);
    if map.determinant().abs() < 1e-9 {
        return false;
    }
    let part = line.nearest(map.inverse() * Point::new(f64::from(at.x), f64::from(at.y)));
    if p.phase == Phase::Press {
        let reach = 9.0 / view.scale();
        let near = handles(app).into_iter().map(|h| (h.0, h.1.distance(at)));
        // The ends come before the middle where they meet.
        let hit = near
            .filter(|h| h.1 <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        app.tools.text_line = hit.map(|(end, _)| Held {
            id: layer.id,
            end,
            span: span(spec, &line),
            from: part,
        });
        return hit.is_some();
    }
    let Some(held) = app.tools.text_line else {
        return false;
    };
    let (closed, total) = (line.closed(), line.total());
    let next = moved(held, part, closed);
    update_text(app, held.id, |s| {
        if let Some(d) = s.dynamic_mut() {
            d.span = next;
        } else if let Some(path) = &mut s.on_path {
            path.start = next[0] * total;
        }
    });
    if p.phase == Phase::Release {
        app.tools.text_line = None;
        if let Some(tab) = app.tab_mut() {
            tab.finish_gesture();
        }
    }
    true
}

/// The span with the handle at `part` of the line.
fn moved(held: Held, part: f32, closed: bool) -> [f32; 2] {
    let [a, b] = held.span;
    // Round a closed line, the nearest way there counts.
    let near = |old: f32, to: f32| {
        if closed { to + (old - to).round() } else { to }
    };
    match held.end {
        End::Start => {
            let to = near(a, part);
            let low = if closed { b - 1.0 } else { 0.0 };
            [to.clamp(low, b - LEAST), b]
        }
        End::Stop => {
            let to = near(b, part);
            let high = if closed { a + 1.0 } else { 1.0 };
            [a, to.clamp(a + LEAST, high)]
        }
        End::Middle => {
            let by = part - held.from;
            let by = if closed {
                by - by.round()
            } else {
                by.clamp(-a, 1.0 - b)
            };
            [a + by, b + by]
        }
    }
}

pub fn draw(app: &PhotogonApp, painter: &Painter, view: View) {
    if app.tools.current != Tool::PathSelect {
        return;
    }
    for (end, at, way) in handles(app) {
        let at = view.to_screen(at);
        let way = way * 1.0;
        let across = vec2(-way.y, way.x);
        let ink = Stroke::new(3.0, Color32::BLACK);
        let light = Stroke::new(1.5, theme::mark());
        for stroke in [ink, light] {
            painter.line_segment([at - across * 9.0, at + across * 9.0], stroke);
        }
        match end {
            End::Middle => {
                painter.circle(at, 4.5, Color32::WHITE, Stroke::new(1.0, Color32::BLACK));
            }
            _ => {
                let sign = if end == End::Start { 1.0 } else { -1.0 };
                let tip = at + way * sign * 7.0;
                let sides = vec![at - across * 5.0, at + across * 5.0, tip];
                let edge = Stroke::new(1.0, Color32::BLACK);
                painter.add(egui::Shape::convex_polygon(sides, Color32::WHITE, edge));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ends_stop_at_each_other_and_go_round() {
        let held = |end, span| Held {
            id: LayerId(1),
            end,
            span,
            from: 0.5,
        };
        let start = held(End::Start, [0.0, 1.0]);
        assert_eq!(moved(start, 0.2, false), [0.2, 1.0]);
        assert_eq!(moved(start, 1.0, false), [1.0 - LEAST, 1.0]);
        // Over the seam of a circle.
        let stop = held(End::Stop, [0.5, 1.0]);
        assert_eq!(moved(stop, 0.1, true), [0.5, 1.1]);
        let middle = held(End::Middle, [0.2, 0.8]);
        let [a, b] = moved(middle, 0.9, false);
        assert!((a - 0.4).abs() < 1e-5 && b == 1.0, "{a} to {b}");
    }
}
