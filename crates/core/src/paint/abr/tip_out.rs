//! Tips as a brush file describes them, and the pictures they need.

use std::sync::Arc;

use super::names;
use crate::fill::Pattern;
use crate::io::psd::for_brushes::{Desc, Val, unique};
use crate::paint::tips::{Bundle, Point};
use crate::paint::{BrushSettings, Dual, Mask, TipKind};

/// Places across and down in the picture of a point's heights.
const GRID: i32 = 11;

/// The pictures that go into the file, each of them once.
#[derive(Default)]
pub(super) struct Shelf {
    pub tips: Vec<(String, Arc<Mask>)>,
    pub textures: Vec<(String, Pattern)>,
}

impl Shelf {
    fn tip(&mut self, mask: &Arc<Mask>) -> String {
        let id = unique((mask.w, mask.h, &mask.data));
        if !self.tips.iter().any(|t| t.0 == id) {
            self.tips.push((id.clone(), mask.clone()));
        }
        id
    }

    /// A texture as a gray pattern; its name and its name in the file.
    pub fn texture(&mut self, mask: &Mask, name: &str) -> Option<(String, String)> {
        let id = unique(("texture", mask.w, mask.h, &mask.data));
        let name = format!("{name} texture");
        if !self.textures.iter().any(|t| t.0 == id) {
            let px = mask.data.iter().map(|&v| [v, v, v, 255]).collect();
            let pattern = Pattern::new(0, &name, mask.w, mask.h, px)?;
            self.textures.push((id.clone(), pattern));
        }
        Some((name, id))
    }
}

fn flips(d: Desc, spacing: f32, x: bool, y: bool) -> Desc {
    d.with("Spcn", Val::percent(spacing * 100.0))
        .with("Intr", Val::Bool(true))
        .with("flipX", Val::Bool(x))
        .with("flipY", Val::Bool(y))
}

fn picture(b: &BrushSettings, id: String, name: &str) -> Desc {
    let d = Desc::new("sampledBrush")
        .with("Dmtr", Val::px(b.size))
        .with("Angl", Val::angle(0.0 - b.angle))
        .with("Rndn", Val::percent(b.roundness * 100.0))
        .with("Nm  ", Val::text(name));
    let d = flips(d, b.spacing, b.flip_x, b.flip_y);
    d.with("sampledData", Val::Text(id))
}

fn disc(b: &BrushSettings) -> Desc {
    let d = Desc::new("computedBrush")
        .with("Dmtr", Val::px(b.size))
        .with("Hrdn", Val::percent(b.hardness * 100.0))
        .with("Angl", Val::angle(0.0 - b.angle))
        .with("Rndn", Val::percent(b.roundness * 100.0));
    flips(d, b.spacing, b.flip_x, b.flip_y)
}

/// Parts of one marked as percents, as `tip_in` tells.
fn bristles(b: &BrushSettings) -> Desc {
    let t = b.bristle;
    let shape = Bundle::ALL.iter().position(|s| s.0 == t.shape);
    let d = Desc::new("dBrush")
        .with("Shp ", Val::Int(shape.unwrap_or(0) as i32))
        .with("Angl", Val::angle(0.0 - b.angle))
        .with("Dmtr", Val::px(b.size))
        .with("Dnst", Val::percent(t.bristles))
        .with("Lngt", Val::percent(t.length))
        .with("clumping", Val::percent(0.25))
        .with("thickness", Val::percent(t.thickness))
        .with("stiffness", Val::percent(t.stiffness))
        .with("physics", Val::Bool(true));
    flips(d, b.spacing, b.flip_x, b.flip_y)
}

/// How high a sharp point stands over each place of a small grid, from 0 to
/// 1, as four bytes a number. Only a point and a square were seen in files.
fn heights(shape: Point) -> Vec<u8> {
    let half = (GRID / 2) as f32;
    let at = |i: i32| (i as f32 - half) / half;
    let all = (0..GRID * GRID).flat_map(|i| {
        let (u, v) = (at(i % GRID), at(i / GRID));
        let r = u.hypot(v);
        let high = match shape {
            Point::Point if r <= 1.0 => 1.0 - r / 2.0,
            Point::Round if r <= 1.0 => 1.0 - r * r / 2.0,
            Point::Flat if v.abs() <= 0.62 => 1.0,
            Point::Triangle if u.abs() <= (v + 1.0) / 2.0 => 1.0,
            Point::Square => 1.0,
            _ => 0.0_f32,
        };
        high.to_le_bytes()
    });
    all.collect()
}

/// A point that wears, or a spray: one record with room for both.
fn living(b: &BrushSettings) -> Desc {
    let sprays = b.tip == TipKind::Airbrush;
    let (e, a) = (b.erodible, b.airbrush);
    let shape = Point::ALL.iter().position(|p| p.0 == e.shape);
    let hard = if sprays { b.hardness } else { 1.0 - e.softness };
    let d = Desc::new("dTips")
        .with("Angl", Val::angle(0.0 - b.angle))
        .with("Dmtr", Val::px(b.size))
        .with("dtipsType", Val::Int(i32::from(sprays)))
        // A spray has the number after those of the points.
        .with(
            "Shp ",
            Val::Int(shape.filter(|_| !sprays).unwrap_or(5) as i32),
        )
        .with("dtipsLengthRatio", Val::percent(100.0))
        .with("dtipsHardness", Val::percent(hard * 100.0))
        .maybe("dtipsGridSize", (!sprays).then_some(Val::Int(GRID)))
        .maybe(
            "dtipsErodibleTipHeightMap",
            (!sprays).then(|| Val::Raw(heights(e.shape))),
        )
        .with("physics", Val::Bool(true));
    // What a point has there when it is new.
    let [cutoff, grain, streaks, drop, drops] = if sprays {
        [1.0, a.granularity, a.distortion, a.spatter, a.drops]
    } else {
        [15.0, 0.0, 0.01, 0.01, 100.0]
    };
    let d = d
        .with("dtipsAirbrushCutoffAngle", Val::Num(f64::from(cutoff)))
        .with("dtipsAirbrushGranularity", Val::percent(grain * 100.0))
        .with("dtipsAirbrushStreakiness", Val::percent(streaks * 100.0))
        .with("dtipsAirbrushSplatSize", Val::percent(drop * 100.0))
        .with("dtipsAirbrushSplatCount", Val::Int(drops.round() as i32));
    flips(d, b.spacing, b.flip_x, b.flip_y)
}

pub(super) fn tip(b: &BrushSettings, own: Option<&Arc<Mask>>, name: &str, to: &mut Shelf) -> Desc {
    match (b.tip, own) {
        (TipKind::Sampled, Some(mask)) => {
            let id = to.tip(mask);
            picture(b, id, name)
        }
        (TipKind::Bristle, _) => bristles(b),
        (TipKind::Erodible | TipKind::Airbrush, _) => living(b),
        // A square is a picture there.
        (TipKind::Square, _) => match Mask::new(64, 64, vec![255; 64 * 64]) {
            Some(mask) => {
                let id = to.tip(&Arc::new(mask));
                picture(b, id, name)
            }
            None => disc(b),
        },
        _ => disc(b),
    }
}

/// The second tip with all that is set for it.
pub(super) fn second(d: &Dual, own: Option<&Arc<Mask>>, name: &str, to: &mut Shelf) -> Desc {
    let desc = Desc::new("dualBrush").with("useDualBrush", Val::Bool(d.enabled));
    if !d.enabled {
        return desc;
    }
    let shape = BrushSettings {
        size: d.size,
        hardness: d.hardness,
        spacing: d.spacing,
        tip: if own.is_some() {
            TipKind::Sampled
        } else {
            TipKind::Round
        },
        ..BrushSettings::default()
    };
    desc.with("Flip", Val::Bool(d.flip))
        .with("Brsh", Val::Obj(tip(&shape, own, name, to)))
        .with("BlnM", Val::pick("BlnM", names::of_meeting(d.mode)))
        .with("useScatter", Val::Bool(true))
        .with("Spcn", Val::percent(100.0))
        .with("Cnt ", Val::Num(f64::from(d.count)))
        .with("bothAxes", Val::Bool(d.both_axes))
        .with("countDynamics", super::preset_out::still())
        .with(
            "scatterDynamics",
            super::preset_out::driven(0, d.scatter, 0.0, 25.0),
        )
}
