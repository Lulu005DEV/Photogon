//! Drawing and moving masks on the picture.

use photogon_core::develop::{Place, Shape, Stroke, Warp};

use super::mask_shape::{handles, level, own, pin};
use super::masks::Kind;
use super::session::Session;
use crate::tools::input::{Phase, Pointer};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grab {
    /// A stroke, or a gradient on its way.
    Draw,
    /// All of it, from this place.
    Move(Place),
    /// One end of a line gradient, or one side of a round one.
    End(usize),
    Turn(f32, f32),
}

pub(super) fn pointer(s: &mut Session, p: Pointer) {
    let Some(warp) = s.warp() else {
        return;
    };
    let at = warp.place(p.x, p.y);
    match p.phase {
        Phase::Press => {
            let grab = press(s, at, &warp, p);
            s.mask.grab = grab;
        }
        Phase::Drag => drag(s, at, &warp, p),
        Phase::Release => {
            s.mask.grab = None;
            let small = s.part_shape().is_some_and(|shape| match shape {
                Shape::Linear { from, to } => from == to,
                Shape::Radial { radii, .. } => radii[0] * radii[1] < 1e-6,
                _ => false,
            });
            // A click without a drag draws nothing.
            if small {
                s.drop_part();
            }
        }
    }
}

fn press(s: &mut Session, at: Place, warp: &Warp, p: Pointer) -> Option<Grab> {
    let size = warp.from;
    let near = |a: Place, reach: f32| {
        let (x, y) = warp.output(a);
        (x - p.x).hypot(y - p.y) * s.view.scale() < reach
    };
    if let Some((op, kind)) = s.mask.adding {
        let shape = match kind {
            Kind::Linear => Shape::Linear { from: at, to: at },
            Kind::Radial => Shape::Radial {
                center: at,
                radii: [0.0; 2],
                angle: 0.0,
                feather: 50.0,
            },
            Kind::Color => Shape::Color {
                picked: s.first_color(at).into_iter().collect(),
                range: 50.0,
            },
            // There at once, or found in the background.
            Kind::Brush | Kind::Luminance | Kind::Subject | Kind::Sky => return None,
        };
        s.mask.adding = None;
        s.add_shape(op, shape);
        return Some(Grab::Draw);
    }
    let picked = s.first_color(at);
    let shape = s.part_shape().cloned();
    if let Some(shape) = &shape {
        for (i, h) in handles(shape, size).into_iter().enumerate() {
            if near(h, 9.0) {
                return Some(Grab::End(i));
            }
        }
    }
    match shape {
        Some(Shape::Brush(_)) => {
            let long = size.0.max(size.1);
            let stroke = Stroke {
                points: vec![at],
                size: s.mask.size / 2.0 / long,
                feather: s.mask.feather / 100.0,
                flow: s.mask.flow / 100.0,
                erase: s.mask.erase != p.alt,
            };
            if let Some(Shape::Brush(list)) = s.part_shape_mut() {
                list.push(stroke);
            }
            return Some(Grab::Draw);
        }
        Some(Shape::Linear { from, to }) => {
            let c = [(from[0] + to[0]) / 2.0, (from[1] + to[1]) / 2.0];
            if near(c, 12.0) {
                return Some(Grab::Move(at));
            }
        }
        Some(Shape::Radial {
            center,
            radii,
            angle,
            ..
        }) => {
            let v = ((at[0] - center[0]) * size.0, (at[1] - center[1]) * size.1);
            let (x, y) = own(v, angle);
            let long = size.0.max(size.1);
            let d = (x / long / radii[0].max(1e-5)).hypot(y / long / radii[1].max(1e-5));
            if d < 1.0 {
                return Some(Grab::Move(at));
            }
            if d < 1.6 {
                return Some(Grab::Turn(v.1.atan2(v.0).to_degrees(), angle));
            }
        }
        Some(Shape::Color { .. }) => {
            if let (Some(c), Some(Shape::Color { picked, .. })) = (picked, s.part_shape_mut()) {
                if !p.shift {
                    picked.clear();
                }
                if picked.len() < 5 {
                    picked.push(c);
                }
            }
            return None;
        }
        Some(Shape::Luminance(_)) => {
            if let (Some(c), Some(Shape::Luminance(l))) = (picked, s.part_shape_mut()) {
                let y = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
                *l = [y - 0.25, y - 0.1, y + 0.1, y + 0.25].map(|v| v.clamp(0.0, 1.0));
            }
            return None;
        }
        Some(Shape::Found(_)) | None => {}
    }
    let list = &s.photo().now.masks;
    let hit = list
        .iter()
        .position(|m| pin(m).is_some_and(|c| near(c, 12.0)));
    if let Some(i) = hit {
        (s.mask.at, s.mask.part) = (Some(i), 0);
        return Some(Grab::Move(at));
    }
    None
}

fn drag(s: &mut Session, at: Place, warp: &Warp, p: Pointer) {
    let size = warp.from;
    let long = size.0.max(size.1);
    let step = s.mask.size * 0.1 / long;
    let Some(grab) = s.mask.grab else {
        return;
    };
    let Some(shape) = s.part_shape_mut() else {
        return;
    };
    let by = |c: Place| ((at[0] - c[0]) * size.0, (at[1] - c[1]) * size.1);
    match (shape, grab) {
        (Shape::Brush(list), Grab::Draw) => {
            if let Some(stroke) = list.last_mut() {
                let far = stroke.points.last().is_none_or(|q| {
                    let (x, y) = by(*q);
                    x.hypot(y) / long > step
                });
                if far {
                    stroke.points.push(at);
                }
            }
        }
        (Shape::Linear { from, to }, Grab::Draw | Grab::End(1)) => {
            *to = level(*from, at, size, p.shift);
        }
        (Shape::Linear { from, to }, Grab::End(_)) => *from = level(*to, at, size, p.shift),
        (Shape::Linear { from, to }, Grab::Move(was)) => {
            for q in [from, to] {
                *q = [q[0] + at[0] - was[0], q[1] + at[1] - was[1]];
            }
            s.mask.grab = Some(Grab::Move(at));
        }
        (Shape::Radial { center, .. }, Grab::Move(was)) => {
            *center = [center[0] + at[0] - was[0], center[1] + at[1] - was[1]];
            s.mask.grab = Some(Grab::Move(at));
        }
        (Shape::Radial { center, radii, .. }, Grab::Draw) => {
            let (x, y) = by(*center);
            *radii = if p.shift {
                [x.hypot(y) / long; 2]
            } else {
                [x.abs() / long, y.abs() / long]
            };
        }
        (
            Shape::Radial {
                center,
                radii,
                angle,
                ..
            },
            Grab::End(i),
        ) => {
            let (x, y) = own(by(*center), *angle);
            let k = i / 2;
            radii[k] = (if k == 0 { x } else { y }.abs() / long).max(0.002);
            if p.shift {
                radii[1 - k] = radii[k];
            }
        }
        (Shape::Radial { center, angle, .. }, Grab::Turn(began, was)) => {
            let v = by(*center);
            *angle = (was + v.1.atan2(v.0).to_degrees() - began + 540.0).rem_euclid(360.0) - 180.0;
        }
        _ => {}
    }
}
