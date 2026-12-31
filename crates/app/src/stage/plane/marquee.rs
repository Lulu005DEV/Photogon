//! An area on the planes, and pictures that float over them.

use super::floats::{handle, size};
use crate::tools::BOX_HANDLES as HANDLES;

use photogon_core::vanish::{Float, Heal};

use super::{Kit, Work};
use crate::tools::input::{Phase, Pointer};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Grab {
    /// A new area from this corner.
    Draw(f64, f64),
    /// The area by its outline, or what it copies from.
    Outline(f64, f64),
    Source(f64, f64),
    /// The floating picture.
    Move(f64, f64),
    /// One of its corners or sides: -1, 0 or 1 across and down.
    Size(i8, i8),
    Turn(f64),
}

pub struct MarqueeKit {
    /// Which sheet, and left, top, right and bottom on it.
    pub area: Option<(usize, [f64; 4])>,
    /// Pixels, and percent.
    pub feather: f32,
    pub opacity: f32,
    pub heal: Heal,
    /// Dragging the area fills it from where it is dragged to.
    pub fills: bool,
    pub float: Option<(usize, Float)>,
    grab: Option<Grab>,
    /// What fills the area while it is dragged for that.
    pub from: Option<(f64, f64)>,
}

impl Default for MarqueeKit {
    fn default() -> Self {
        Self {
            area: None,
            feather: 1.0,
            opacity: 100.0,
            heal: Heal::Off,
            fills: false,
            float: None,
            grab: None,
            from: None,
        }
    }
}

pub(super) fn pointer(w: &mut Work, p: &Pointer) {
    let at = (f64::from(p.x), f64::from(p.y));
    match p.phase {
        Phase::Press => press(w, p, at),
        Phase::Drag => drag(w, p, at),
        Phase::Release => {
            let grab = w.marquee.grab.take();
            if let (Some(Grab::Source(u, v)), Some(to)) = (grab, w.marquee.from.take()) {
                w.fill_area((to.0 - u, to.1 - v));
            }
            let small = |a: [f64; 4]| a[2] - a[0] < 2.0 || a[3] - a[1] < 2.0;
            if w.marquee.area.is_some_and(|a| small(a.1)) {
                w.marquee.area = None;
            }
        }
    }
}

fn press(w: &mut Work, p: &Pointer, at: (f64, f64)) {
    if let Some((i, float)) = w.marquee.float.clone() {
        let near = 9.0 / f64::from(w.easel.view.scale());
        let sheet = w.sheets[i].as_ref();
        let shown = |q: (f64, f64)| sheet.and_then(|s| s.out(q.0, q.1));
        let close = |q: (f64, f64), by: f64| {
            shown(q).is_some_and(|q| (q.0 - at.0).hypot(q.1 - at.1) < near * by)
        };
        if w.kit == Kit::Transform {
            let hit = HANDLES.iter().find(|h| close(handle(&float, **h), 1.0));
            if let Some(h) = hit {
                w.note_step();
                w.marquee.grab = Some(Grab::Size(h.0, h.1));
                return;
            }
        }
        if let Some((u, v)) = w.on_sheet(i, at.0, at.1) {
            let (s, t) = float.frame(u, v);
            if (0.0..=1.0).contains(&s) && (0.0..=1.0).contains(&t) {
                w.note_step();
                if p.alt {
                    // A copy stays behind.
                    let kept = w.marquee.float.clone();
                    w.lay_down();
                    w.marquee.float = kept;
                }
                w.marquee.grab = Some(Grab::Move(u - float.center.0, v - float.center.1));
                return;
            }
            let round = HANDLES.iter().any(|h| close(handle(&float, *h), 3.5));
            if w.kit == Kit::Transform && round {
                w.note_step();
                let a = (v - float.center.1).atan2(u - float.center.0).to_degrees();
                w.marquee.grab = Some(Grab::Turn(a - float.angle));
                return;
            }
        }
        // A click beside it puts it down.
        w.note_step();
        w.lay_down();
        return;
    }
    if w.kit == Kit::Transform {
        w.note = "Paste a picture, or drag a marquee with Alt, to have something to transform.";
        return;
    }
    if let Some((i, [l, t, r, b])) = w.marquee.area
        && let Some((u, v)) = w.on_sheet(i, at.0, at.1)
        && u >= l
        && u <= r
        && v >= t
        && v <= b
    {
        w.marquee.grab = Some(if p.alt {
            w.note_step();
            w.float_area();
            let c = w.marquee.float.as_ref().map_or((u, v), |f| f.1.center);
            Grab::Move(u - c.0, v - c.1)
        } else if p.ctrl != w.marquee.fills {
            Grab::Source(u, v)
        } else {
            Grab::Outline(u - l, v - t)
        });
        return;
    }
    let Some((i, u, v)) = w.sheet_at(at.0, at.1) else {
        w.marquee.area = None;
        w.note = "Begin on a plane.";
        return;
    };
    w.note = "";
    w.marquee.area = Some((i, [u, v, u, v]));
    w.marquee.grab = Some(Grab::Draw(u, v));
}

fn drag(w: &mut Work, p: &Pointer, at: (f64, f64)) {
    let Some(grab) = w.marquee.grab else {
        return;
    };
    let sheet = w.marquee.float.as_ref().map(|f| f.0);
    let Some(i) = sheet.or(w.marquee.area.map(|a| a.0)) else {
        return;
    };
    let Some((u, v)) = w.on_sheet(i, at.0, at.1) else {
        return;
    };
    match grab {
        Grab::Draw(a, b) => {
            let (mut du, mut dv) = (u - a, v - b);
            if p.shift {
                let side = du.abs().max(dv.abs());
                (du, dv) = (side.copysign(du), side.copysign(dv));
            }
            let area = [a.min(a + du), b.min(b + dv), a.max(a + du), b.max(b + dv)];
            w.marquee.area = Some((i, area));
        }
        Grab::Outline(a, b) => {
            if let Some((_, r)) = &mut w.marquee.area {
                let (wide, tall) = (r[2] - r[0], r[3] - r[1]);
                *r = [u - a, v - b, u - a + wide, v - b + tall];
            }
        }
        Grab::Source(..) => w.marquee.from = Some((u, v)),
        Grab::Move(a, b) => {
            if let Some((_, f)) = &mut w.marquee.float {
                f.center = (u - a, v - b);
            }
        }
        Grab::Turn(from) => {
            if let Some((_, f)) = &mut w.marquee.float {
                let a = (v - f.center.1).atan2(u - f.center.0).to_degrees() - from;
                let a = if p.shift {
                    (a / 15.0).round() * 15.0
                } else {
                    a
                };
                f.angle = (a + 540.0).rem_euclid(360.0) - 180.0;
            }
        }
        Grab::Size(x, y) => {
            if let Some((_, f)) = &mut w.marquee.float {
                size(f, (x, y), (u, v), (p.shift, p.alt));
            }
        }
    }
}
