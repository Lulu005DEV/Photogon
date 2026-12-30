//! Dragging the pins of Blur Gallery and what shapes them.

use super::Work;
use super::blur_pins::*;
use crate::stage::easel::Shown;
use crate::tools::input::{Phase, Pointer};
use egui::{Pos2, pos2};
use photogon_core::filter::window::{Blurs, Large, Track, curve};

/// What a press takes hold of. `reach` is in pixels of the picture.
pub(super) fn found(b: &Blurs, pick: Option<Pin>, at: Pos2, reach: f32) -> Option<(Pin, Hold)> {
    let near = |p: Pos2| p.distance(at) <= reach;
    // The handles of the chosen pin come first.
    if let Some(pin) = pick {
        let shape = match pin.kind {
            Kind::Iris => b
                .irises
                .get(pin.at)
                .map(|i| axes(i.at, i.radius, i.angle, i.inner)),
            Kind::Spin => b
                .spins
                .get(pin.at)
                .map(|s| axes(s.at, s.radius, s.angle, s.inner)),
            _ => None,
        };
        if let Some(all) = shape {
            if near(all[4]) {
                return Some((pin, Hold::Inner));
            }
            if let Some(i) = all[..4].iter().position(|p| near(*p)) {
                return Some((pin, Hold::Axis(i)));
            }
        }
    }
    if b.used.path {
        for (n, t) in b.paths.iter().enumerate() {
            let pin = Pin {
                kind: Kind::Path,
                at: n,
            };
            if let Some(i) = t.points.iter().position(|p| near(pos2(p.0, p.1))) {
                return Some((pin, Hold::Point(i)));
            }
        }
    }
    let all = middles(b);
    if let Some((pin, _)) = all.iter().find(|(_, p)| near(*p)) {
        return Some((*pin, Hold::Middle));
    }
    let ring = |p: Pos2| (p.distance(at) - reach / 8.0 * RING).abs() <= reach * 0.6;
    if let Some((pin, _)) = all.iter().find(|(pin, p)| {
        Some(*pin) == pick && ring(*p) && !matches!(pin.kind, Kind::Path | Kind::Spin)
    }) {
        return Some((*pin, Hold::Ring));
    }
    let tilt = pick.filter(|p| p.kind == Kind::Tilt);
    let (pin, t) = tilt.and_then(|p| Some((p, b.tilts.get(p.at)?)))?;
    let off = t.off((at.x, at.y)).abs();
    if (off - t.band).abs() <= reach {
        return Some((pin, Hold::Band));
    }
    ((off - t.full).abs() <= reach).then_some((pin, Hold::Full))
}

pub(super) fn pointers(w: &mut Work, shown: &Shown) {
    let reach = 8.0 / shown.view.scale();
    let size = (w.doc.width as f32, w.doc.height as f32);
    for p in &shown.pointers {
        match p.phase {
            Phase::Press => press(w, p, reach, size),
            _ => follow(w, p),
        }
        if p.phase == Phase::Release {
            (w.blur.hold, w.blur.from) = (None, None);
        }
    }
}

pub(super) fn press(w: &mut Work, p: &Pointer, reach: f32, size: (f32, f32)) {
    let at = pos2(p.x, p.y);
    w.note_step();
    let (kind, pick) = (w.blur.kind, w.blur.pick);
    let Large::BlurGallery(b) = &mut w.large else {
        return;
    };
    let (pin, hold) = match found(b, pick, at, reach) {
        Some(found) => found,
        None => {
            // On a path, a click puts a point into it.
            let line = |t: &Track| {
                curve(&t.points).windows(2).any(|q| {
                    let (a, b) = (pos2(q[0].0, q[0].1), pos2(q[1].0, q[1].1));
                    let way = b - a;
                    let t = (at - a).dot(way) / way.length_sq().max(1e-6);
                    (a + way * t.clamp(0.0, 1.0)).distance(at) <= reach
                })
            };
            let on = b.paths.iter().position(line).filter(|_| b.used.path);
            if let Some(n) = on {
                let i = into(&mut b.paths[n], at);
                let pin = Pin {
                    kind: Kind::Path,
                    at: n,
                };
                w.look.touch();
                (pin, Hold::Point(i))
            } else {
                let pin = added(b, kind, at, size);
                w.look.touch();
                if kind == Kind::Path {
                    // The far end follows the pointer.
                    b.paths[pin.at].points = vec![(at.x, at.y); 2];
                    (pin, Hold::Point(1))
                } else {
                    (pin, Hold::Middle)
                }
            }
        }
    };
    w.blur.from = Some((at, b.clone()));
    w.blur.pick = Some(pin);
    w.blur.kind = pin.kind;
    w.blur.hold = Some(hold);
}

/// Puts a point into a path where it is nearest.
pub(super) fn into(t: &mut Track, at: Pos2) -> usize {
    let far = |i: usize| {
        let (a, b) = (t.points[i], t.points[i + 1]);
        pos2(a.0, a.1).distance(at) + pos2(b.0, b.1).distance(at)
            - pos2(a.0, a.1).distance(pos2(b.0, b.1))
    };
    let best = (0..t.points.len() - 1).min_by(|a, b| far(*a).total_cmp(&far(*b)));
    let i = best.unwrap_or(0) + 1;
    t.points.insert(i, (at.x, at.y));
    i
}

pub(super) fn follow(w: &mut Work, p: &Pointer) {
    let at = pos2(p.x, p.y);
    let (Some(pin), Some(hold), Some((start, was))) =
        (w.blur.pick, w.blur.hold, w.blur.from.clone())
    else {
        return;
    };
    let by = at - start;
    let Some(b) = w.blurs() else {
        return;
    };
    let moved = |p: (f32, f32)| (p.0 + by.x, p.1 + by.y);
    let i = pin.at;
    match (pin.kind, hold) {
        (_, Hold::Ring) => {
            let middle = middles(&was).into_iter().find(|m| m.0 == pin);
            if let (Some((_, m)), Some(blur)) = (middle, blur_of(b, pin)) {
                let d = at - m;
                let turn = d.x.atan2(-d.y).rem_euclid(std::f32::consts::TAU);
                *blur = (turn / std::f32::consts::TAU * RING_MOST).round();
            }
        }
        (Kind::Field, _) if i < b.fields.len() => b.fields[i].at = moved(was.fields[i].at),
        (Kind::Iris, Hold::Middle) => b.irises[i].at = moved(was.irises[i].at),
        (Kind::Iris, _) if i < b.irises.len() => {
            let (o, n) = (&was.irises[i], &mut b.irises[i]);
            shape(
                (o.at, o.radius, o.angle),
                hold,
                at,
                p.shift,
                (&mut n.radius, &mut n.angle, &mut n.inner),
            );
        }
        (Kind::Spin, Hold::Middle) => b.spins[i].at = moved(was.spins[i].at),
        (Kind::Spin, _) if i < b.spins.len() => {
            let (o, n) = (&was.spins[i], &mut b.spins[i]);
            shape(
                (o.at, o.radius, o.angle),
                hold,
                at,
                p.shift,
                (&mut n.radius, &mut n.angle, &mut n.inner),
            );
        }
        (Kind::Tilt, Hold::Middle) => b.tilts[i].at = moved(was.tilts[i].at),
        (Kind::Tilt, _) if i < b.tilts.len() => {
            let t = &mut b.tilts[i];
            // Far from the middle a line turns, near it it moves.
            let along = (at - pos2(t.at.0, t.at.1)).length() - t.off((at.x, at.y)).abs();
            let off = t.off((at.x, at.y)).abs();
            if p.shift || along > t.full * 1.5 && hold == Hold::Band {
                let a = start - pos2(t.at.0, t.at.1);
                let c = at - pos2(t.at.0, t.at.1);
                t.angle = was.tilts[i].angle + c.angle() - a.angle();
            } else if hold == Hold::Band {
                t.band = off.min(t.full - 1.0).max(0.0);
            } else {
                t.full = off.max(t.band + 1.0);
            }
        }
        (Kind::Path, Hold::Point(k)) => {
            if let Some(q) = b.paths.get_mut(i).and_then(|t| t.points.get_mut(k)) {
                *q = (at.x, at.y);
            }
        }
        _ => {}
    }
    w.look.touch();
}

pub(super) type Shape<'a> = (&'a mut (f32, f32), &'a mut f32, &'a mut f32);

/// An ellipse pulled at the end of one of its axes. Shift keeps it a circle.
pub(super) fn shape(
    (middle, radius, angle): ((f32, f32), (f32, f32), f32),
    hold: Hold,
    at: Pos2,
    round: bool,
    (r, a, inner): Shape,
) {
    let d = at - pos2(middle.0, middle.1);
    match hold {
        Hold::Axis(k) => {
            let long = d.length().max(4.0);
            use std::f32::consts::{FRAC_PI_2, PI, TAU};
            let turn = d.angle() - angle - k as f32 * FRAC_PI_2;
            *a = angle + (turn + PI).rem_euclid(TAU) - PI;
            if round {
                *r = (long, long);
            } else if k % 2 == 0 {
                r.0 = long;
            } else {
                r.1 = long;
            }
        }
        Hold::Inner => {
            let (sin, cos) = angle.sin_cos();
            let u = (d.x * cos + d.y * sin) / radius.0;
            let v = (d.y * cos - d.x * sin) / radius.1;
            *inner = u.hypot(v).clamp(0.02, 0.98);
        }
        _ => {}
    }
}
