//! Making planes and folding others off them.

use photogon_core::vanish::{Planes, Sheet, Side, Wing};

use super::{Kit, Work};
use crate::tools::input::{Phase, Pointer};

/// What is being dragged of the planes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Held {
    /// A corner of the first plane of a sheet.
    Corner(usize, usize),
    /// The middle of a side of the first plane: both of its corners.
    Side(usize, Side, (f64, f64)),
    /// All of a sheet.
    Sheet(usize, (f64, f64)),
    /// The far side of plane `.1` of sheet `.0`.
    Reach(usize, usize),
    /// The same of a new plane, which may still fold either way.
    Tear(usize, usize),
}

/// How near the pointer has to be, in points.
const NEAR: f64 = 9.0;

/// Four clicks make a plane.
pub(super) fn create(w: &mut Work, p: &Pointer) {
    if p.phase != Phase::Press {
        return;
    }
    let at = (f64::from(p.x), f64::from(p.y));
    w.corners.push(at);
    w.note = "";
    if w.corners.len() < 4 {
        return;
    }
    let made: Vec<_> = std::mem::take(&mut w.corners);
    let corners = in_order([made[0], made[1], made[2], made[3]]);
    let planes = Planes::new(corners);
    let size = (w.canvas.w as u32, w.canvas.h as u32);
    if Sheet::new(&planes, size).is_none() {
        w.note = "Those corners do not make a plane. Go round it, corner by corner.";
        return;
    }
    w.note_step();
    w.planes.push(planes);
    w.fold();
    w.chosen = Some((w.planes.len() - 1, 0));
    w.kit = Kit::Edit;
}

/// Corners clicked in any order round the plane, beginning at the top left.
fn in_order(c: [(f64, f64); 4]) -> [(f64, f64); 4] {
    let turn: f64 = (0..4)
        .map(|i| c[i].0 * c[(i + 1) % 4].1 - c[(i + 1) % 4].0 * c[i].1)
        .sum();
    let mut c = c;
    if turn < 0.0 {
        c.reverse();
    }
    let first = (0..4)
        .min_by(|a, b| (c[*a].0 + c[*a].1).total_cmp(&(c[*b].0 + c[*b].1)))
        .unwrap_or(0);
    c.rotate_left(first);
    c
}

/// The middle of a side of a plane, in the picture.
pub(super) fn middle(s: &Sheet, plane: usize, side: Side) -> Option<(f64, f64)> {
    let p = s.panels.get(plane)?;
    let [a, b] = p.side(side);
    p.out((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0)
}

fn press(w: &Work, at: (f64, f64)) -> Option<(Held, (usize, usize))> {
    let near = NEAR / f64::from(w.easel.view.scale());
    let close = |q: (f64, f64)| (q.0 - at.0).hypot(q.1 - at.1) < near;
    for (i, planes) in w.planes.iter().enumerate().rev() {
        if let Some(c) = planes.corners.iter().position(|c| close(*c)) {
            return Some((Held::Corner(i, c), (i, 0)));
        }
        let Some(sheet) = &w.sheets[i] else {
            continue;
        };
        for (k, wing) in planes.wings.iter().enumerate().rev() {
            if middle(sheet, k + 1, wing.side).is_some_and(close) {
                return Some((Held::Reach(i, k + 1), (i, k + 1)));
            }
        }
        for side in Side::ALL {
            if middle(sheet, 0, side).is_some_and(close) {
                return Some((Held::Side(i, side, at), (i, 0)));
            }
        }
    }
    let (i, ..) = w.sheet_at(at.0, at.1)?;
    let plane = w.sheets[i].as_ref()?.find(at.0, at.1)?.0;
    Some((Held::Sheet(i, at), (i, plane)))
}

/// The side whose middle is near, of any plane: for folding one off it.
fn free_side(w: &Work, at: (f64, f64)) -> Option<(usize, usize, Side)> {
    let near = NEAR * 1.5 / f64::from(w.easel.view.scale());
    for (i, sheet) in w.sheets.iter().enumerate().rev() {
        let Some(sheet) = sheet else {
            continue;
        };
        for plane in (0..sheet.panels.len()).rev() {
            for side in Side::ALL {
                let there = middle(sheet, plane, side);
                if there.is_some_and(|q| (q.0 - at.0).hypot(q.1 - at.1) < near) {
                    return Some((i, plane, side));
                }
            }
        }
    }
    None
}

pub(super) fn edit(w: &mut Work, p: &Pointer) {
    let at = (f64::from(p.x), f64::from(p.y));
    match p.phase {
        Phase::Press if p.ctrl => {
            // Tears a new plane off a side.
            if let Some((i, on, side)) = free_side(w, at) {
                w.note_step();
                let wings = &mut w.planes[i].wings;
                wings.push(Wing {
                    on,
                    side,
                    angle: w.angle,
                    length: 0.02,
                });
                let plane = wings.len();
                w.held = Some(Held::Tear(i, plane));
                w.chosen = Some((i, plane));
                w.fold();
            }
        }
        Phase::Press => {
            let found = press(w, at);
            w.chosen = found.map(|f| f.1);
            w.held = found.map(|f| f.0);
            if w.held.is_some() {
                w.note_step();
            }
        }
        Phase::Drag => drag(w, at),
        Phase::Release => {
            w.held = None;
            // A click that changed nothing is no step.
            if w.steps.past().last().is_some_and(|m| {
                m.planes == w.planes && m.pixels.same_as(&w.pixels) && m.area == w.marquee.area
            }) {
                w.steps.forget();
            }
        }
    }
}

fn drag(w: &mut Work, at: (f64, f64)) {
    let Some(held) = w.held else {
        return;
    };
    let size = (w.canvas.w as u32, w.canvas.h as u32);
    let sheet = match held {
        Held::Corner(i, _) | Held::Side(i, ..) | Held::Sheet(i, _) => i,
        Held::Reach(i, _) | Held::Tear(i, _) => i,
    };
    let mut next = w.planes[sheet].clone();
    match held {
        Held::Corner(_, c) => next.corners[c] = at,
        Held::Side(i, side, from) => {
            let [a, b] = match side {
                Side::Left => [0, 3],
                Side::Top => [0, 1],
                Side::Right => [1, 2],
                Side::Bottom => [3, 2],
            };
            for c in [a, b] {
                let q = &mut next.corners[c];
                *q = (q.0 + at.0 - from.0, q.1 + at.1 - from.1);
            }
            w.held = Some(Held::Side(i, side, at));
        }
        Held::Sheet(i, from) => {
            for q in &mut next.corners {
                *q = (q.0 + at.0 - from.0, q.1 + at.1 - from.1);
            }
            w.held = Some(Held::Sheet(i, at));
        }
        Held::Reach(i, plane) => {
            if let (Some(sheet), Some(wing)) = (&w.sheets[i], next.wings.get_mut(plane - 1)) {
                wing.length = sheet.reach(wing.on, wing.side, wing.angle, at).0;
            }
        }
        Held::Tear(i, plane) => {
            if let (Some(sheet), Some(wing)) = (&w.sheets[i], next.wings.get_mut(plane - 1)) {
                // Whichever way comes nearer to the pointer.
                let ways = [w.angle, -w.angle];
                let tried = ways.map(|a| (a, sheet.reach(wing.on, wing.side, a, at)));
                let near = tried.iter().min_by(|a, b| a.1.1.total_cmp(&b.1.1));
                if let Some((angle, (length, _))) = near {
                    (wing.angle, wing.length) = (*angle, *length);
                }
            }
        }
    }
    // Corners that make no plane are not taken.
    if Sheet::new(&next, size).is_some() {
        w.planes[sheet] = next;
        w.fold();
    }
}

impl Work {
    /// The angle of the chosen plane, if it was folded off another.
    pub fn chosen_angle(&self) -> Option<f64> {
        let (i, plane) = self.chosen?;
        let wing = plane.checked_sub(1)?;
        self.planes.get(i)?.wings.get(wing).map(|w| w.angle)
    }

    pub fn set_angle(&mut self, angle: f64) {
        self.angle = angle;
        let Some((i, plane)) = self.chosen else {
            return;
        };
        let wing = plane.checked_sub(1);
        if let Some(wing) = wing.and_then(|k| self.planes.get_mut(i)?.wings.get_mut(k)) {
            wing.angle = angle;
            self.fold();
        }
    }

    /// Takes out the chosen plane with what hangs on it.
    pub fn drop_plane(&mut self) {
        let Some((i, plane)) = self.chosen.take().filter(|c| c.0 < self.planes.len()) else {
            return;
        };
        self.note_step();
        if !self.planes[i].remove(plane) {
            self.planes.remove(i);
        }
        self.marquee.area = None;
        self.fold();
    }
}
