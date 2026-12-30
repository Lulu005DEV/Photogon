//! The box, the size handles and the corner-radius handles of the active
//! shape, while a shape tool or Path Selection is chosen. The shape stays
//! live: its radii and stroke keep their size.

use egui::{Color32, Painter, Pos2, Stroke, pos2};
use kurbo::{Affine, Point};
use photogon_core::doc::ShapeSpec;
use photogon_core::vector::live;
use photogon_core::{LayerId, LayerKind};

use super::overlay::{handle, line};
pub use super::shape_grips::Grip;
use super::shape_grips::{REACH, SIZES, TURNING, on, radius_spots, rounded, sized};
use super::{Phase, Pointer, Tool, shaping};
use crate::app::PhotogonApp;
use crate::canvas::view::View;
use crate::theme;

#[derive(Clone, Debug)]
pub struct Grab {
    pub grip: Grip,
    layer: LayerId,
    start: ShapeSpec,
    offset: (i32, i32),
    from: Point,
}

/// The active shape, if its handles are on show.
fn shown(app: &PhotogonApp) -> Option<(LayerId, &ShapeSpec, (i32, i32))> {
    let tool = app.tools.current;
    if !(shaping::draws(tool) || tool == Tool::PathSelect) || app.tools.shape_layer.is_some() {
        return None;
    }
    let tab = app.tab()?;
    let layer = tab.doc.active_layer()?;
    if !layer.props.visible || layer.props.locks.pixels || layer.locks().position {
        return None;
    }
    match &layer.props.kind {
        LayerKind::Shape(s) => Some((layer.id, s, layer.props.offset)),
        _ => None,
    }
}

/// From the shape's own box to the canvas.
fn to_canvas(spec: &ShapeSpec, offset: (i32, i32)) -> Affine {
    Affine::translate((f64::from(offset.0), f64::from(offset.1))) * Affine::new(spec.transform)
}

/// How big one screen point is in the shape's own box.
fn unit(map: Affine, view: View) -> f64 {
    let scale = map.determinant().abs().sqrt().max(1e-6);
    1.0 / (scale * f64::from(view.scale()))
}

fn hit(spec: &ShapeSpec, offset: (i32, i32), view: View, at: Pos2) -> Option<Grip> {
    let map = to_canvas(spec, offset);
    let b = live::local_box(spec)?;
    let screen = |p: Point| {
        let p = map * p;
        view.to_screen(pos2(p.x as f32, p.y as f32))
    };
    let pointer = view.to_screen(at);
    let near = |p: Point, reach: f32| screen(p).distance(pointer) <= reach;
    if spec.is_line() {
        let ends = [Point::ZERO, Point::new(b.x1, b.y1)];
        return ends
            .iter()
            .position(|&p| near(p, REACH))
            .map(|i| Grip::End(i == 1));
    }
    let spots = radius_spots(spec, b, unit(map, view));
    if let Some(i) = spots.iter().position(|&p| near(p, REACH - 1.0)) {
        return Some(Grip::Radius(i));
    }
    if let Some(&(x, y)) = SIZES.iter().find(|&&h| near(on(b, h), REACH)) {
        return Some(Grip::Size(x, y));
    }
    let inside = map.inverse() * Point::new(f64::from(at.x), f64::from(at.y));
    let corner = |h: &&(i8, i8)| h.0 != 0 && h.1 != 0;
    (!b.contains(inside)
        && SIZES
            .iter()
            .filter(corner)
            .any(|&h| near(on(b, h), TURNING)))
    .then_some(Grip::Turn)
}

/// The handle under the pointer, for the cursor.
pub fn hovered(app: &PhotogonApp, view: View) -> Option<Grip> {
    let (_, spec, offset) = shown(app)?;
    let (x, y) = app.tools.hover?;
    hit(spec, offset, view, pos2(x, y))
}

/// Takes the pointer if it is on a handle. True while one is held.
pub fn pointer(app: &mut PhotogonApp, view: View, p: Pointer) -> bool {
    let at = Point::new(f64::from(p.x), f64::from(p.y));
    if p.phase == Phase::Press {
        let found = shown(app).and_then(|(layer, spec, offset)| {
            let grip = hit(spec, offset, view, pos2(p.x, p.y)).filter(|_| !p.ctrl)?;
            Some(Grab {
                grip,
                layer,
                start: spec.clone(),
                offset,
                from: at,
            })
        });
        app.tools.shape_grab = found;
        return app.tools.shape_grab.is_some();
    }
    let Some(g) = app.tools.shape_grab.clone() else {
        return false;
    };
    let mut spec = g.start.clone();
    let map = to_canvas(&g.start, g.offset);
    let back = map.inverse();
    let (from, to) = (back * g.from, back * at);
    if let Some(b) = live::local_box(&g.start) {
        match g.grip {
            Grip::Size(x, y) => {
                // The handle keeps its distance to the pointer.
                let to = on(b, (x, y)) + (to - from);
                live::resize(&mut spec, b, sized(b, (x, y), to, p));
            }
            Grip::End(second) => {
                let (dx, dy) = ((to.x - from.x) as f32, (to.y - from.y) as f32);
                if second {
                    (spec.width, spec.height) = (spec.width + dx, spec.height + dy);
                } else {
                    (spec.width, spec.height) = (spec.width - dx, spec.height - dy);
                    let m = Affine::new(spec.transform) * Affine::translate((to - from).to_owned());
                    spec.transform = m.as_coeffs();
                }
            }
            Grip::Radius(i) => {
                live::set_radii(&mut spec.kind, rounded(&g.start, b, i, from, to, p.alt));
            }
            Grip::Turn => {
                let middle = map * b.center();
                let angle = |q: Point| (q - middle).atan2();
                let mut by = (angle(at) - angle(g.from)).to_degrees();
                if p.shift {
                    by = (by / 15.0).round() * 15.0;
                }
                let own = middle - kurbo::Vec2::new(f64::from(g.offset.0), f64::from(g.offset.1));
                live::turn(&mut spec, by, own);
            }
        }
    }
    if let Some(n) = live::numbers(&spec) {
        app.tools.drawn = Some((n.w as f32, n.h as f32));
    }
    crate::panels::vector::update_shape(app, g.layer, spec);
    if p.phase == Phase::Release {
        app.tools.shape_grab = None;
        app.tools.drawn = None;
        if let Some(tab) = app.tab_mut() {
            tab.finish_gesture();
        }
    }
    true
}

pub fn draw(app: &PhotogonApp, painter: &Painter, view: View) {
    let Some((_, spec, offset)) = shown(app) else {
        return;
    };
    let map = to_canvas(spec, offset);
    let Some(b) = live::local_box(spec) else {
        return;
    };
    let screen = |p: Point| {
        let p = map * p;
        view.to_screen(pos2(p.x as f32, p.y as f32))
    };
    super::pen_view::outline(
        painter,
        view,
        &photogon_core::vector::path_of_shape(spec, offset, ""),
    );
    if spec.is_line() {
        handle(painter, screen(Point::ZERO));
        handle(painter, screen(Point::new(b.x1, b.y1)));
        return;
    }
    let corners = [(-1, -1), (1, -1), (1, 1), (-1, 1)].map(|h| screen(on(b, h)));
    for i in 0..4 {
        line(painter, corners[i], corners[(i + 1) % 4]);
    }
    for h in SIZES {
        handle(painter, screen(on(b, h)));
    }
    for p in radius_spots(spec, b, unit(map, view)) {
        let at = screen(p);
        painter.circle_filled(at, 5.0, Color32::WHITE);
        painter.circle_stroke(at, 5.0, Stroke::new(1.0, theme::mark()));
        painter.circle_filled(at, 1.8, theme::mark());
    }
}
