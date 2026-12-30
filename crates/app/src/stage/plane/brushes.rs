//! The stamp and the brush along the planes.

use photogon_core::color::to_f32;
use photogon_core::vanish::{Heal, How, Tip, Work as Stroke};
use photogon_core::{IRect, Rgba8};

use super::{Kit, Work};
use crate::tools::input::{Phase, Pointer};

pub struct BrushKit {
    /// Pixels, and percents.
    pub size: f32,
    pub hardness: f32,
    pub opacity: f32,
    pub heal: Heal,
    /// The stamp keeps its distance to the source from stroke to stroke.
    pub aligned: bool,
    pub color: Rgba8,
    /// Where the stamp takes from: which sheet, and where on it.
    pub source: Option<(usize, f64, f64)>,
    offset: Option<(f64, f64)>,
    stroke: Option<(usize, Stroke, (f64, f64))>,
}

impl BrushKit {
    pub fn new(canvas: IRect, color: Rgba8) -> Self {
        Self {
            size: (canvas.w.max(canvas.h) as f32 / 14.0).round().max(8.0),
            hardness: 50.0,
            opacity: 100.0,
            heal: Heal::Off,
            aligned: true,
            color,
            source: None,
            offset: None,
            stroke: None,
        }
    }

    /// Where the stamp takes from while the pointer is at (`u`, `v`).
    pub fn taken(&self, sheet: usize, u: f64, v: f64) -> Option<(f64, f64)> {
        let (_, su, sv) = self.source.filter(|s| s.0 == sheet)?;
        let kept = self
            .offset
            .filter(|_| self.aligned || self.stroke.is_some());
        Some(kept.map_or((su, sv), |(a, b)| (u + a, v + b)))
    }
}

pub(super) fn pointer(w: &mut Work, p: &Pointer) {
    let at = (f64::from(p.x), f64::from(p.y));
    match p.phase {
        Phase::Press => {
            let Some((i, u, v)) = w.sheet_at(at.0, at.1) else {
                w.note = "Begin on a plane.";
                return;
            };
            w.note = "";
            let straight = p.shift.then_some(w.last).flatten();
            if w.kit == Kit::Stamp && p.alt {
                (w.brush.source, w.brush.offset) = (Some((i, u, v)), None);
                return;
            }
            let Some(how) = how(w, i, (u, v)) else {
                w.note = "Alt+click where the stamp should copy from, on the same planes.";
                return;
            };
            w.note_step();
            let b = &w.brush;
            let tip = Tip {
                radius: f64::from(b.size) / 2.0,
                hardness: f64::from(b.hardness) / 100.0,
                opacity: b.opacity / 100.0,
            };
            let soft = f64::from(w.marquee.feather);
            let within = w.marquee.area.filter(|a| a.0 == i).map(|a| (a.1, soft));
            let stroke = Stroke::new(&w.pixels, w.source(), w.canvas, how, tip);
            let mut stroke = stroke.healing(b.heal).within(within);
            if let Some(sheet) = &w.sheets[i] {
                let from = straight.filter(|l| l.0 == i).map_or((u, v), |l| l.1);
                stroke.stroke(&mut w.pixels, sheet, from, (u, v));
            }
            w.brush.stroke = Some((i, stroke, (u, v)));
        }
        Phase::Drag => {
            let Some((i, ..)) = w.brush.stroke else {
                return;
            };
            let to = w.on_sheet(i, at.0, at.1);
            if let (Some(to), Some((_, stroke, last)), Some(sheet)) =
                (to, w.brush.stroke.as_mut(), w.sheets[i].as_ref())
            {
                stroke.stroke(&mut w.pixels, sheet, *last, to);
                *last = to;
            }
        }
        Phase::Release => {
            if let Some((i, stroke, last)) = w.brush.stroke.take()
                && let Some(sheet) = &w.sheets[i]
            {
                stroke.end(&mut w.pixels, sheet);
                w.last = Some((i, last));
            }
        }
    }
}

fn how(w: &mut Work, sheet: usize, at: (f64, f64)) -> Option<How> {
    if w.kit == Kit::Brush {
        let c = to_f32(w.brush.color);
        return Some(How::Color([c[0], c[1], c[2]]));
    }
    let (_, u, v) = w.brush.source.filter(|s| s.0 == sheet)?;
    let kept = w.brush.offset.filter(|_| w.brush.aligned);
    let by = kept.unwrap_or((u - at.0, v - at.1));
    w.brush.offset = Some(by);
    Some(How::Copy(by.0, by.1))
}

/// The color under the pointer, for the brush.
pub(super) fn picked(w: &mut Work, p: &Pointer) -> Option<Rgba8> {
    let px = w.source().get(p.x as i32, p.y as i32);
    if px[3] <= 0.0 {
        return None;
    }
    let mut c = px.map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
    c[3] = 255;
    w.brush.color = c;
    Some(c)
}
