//! What a brush file says of a tip: its size, angle and kind.

use ag_psd::descriptor::Descriptor;

use super::Pictures;
use crate::io::psd::settings::{number, text, yes};
use crate::paint::tips::{Airbrush, Bristle, Bundle, Erodible, Point};
use crate::paint::{BrushSettings, Mask, TipKind};
use std::sync::Arc;

/// A share written in percent.
pub(super) fn share(d: &Descriptor, key: &str) -> Option<f32> {
    number(d, key).map(|v| v as f32 / 100.0)
}

/// What `dtipsType` says for a spray; 0 is a point that wears.
pub(super) const SPRAY: f64 = 1.0;

/// Bristles are kept as parts of one although they are marked as percents:
/// a length of 137% is 1.37. (Seen in files written by Photoshop.) A length
/// starts at 25%, so numbers that are percents after all can be told.
fn bundle(d: &Descriptor) -> Bristle {
    let normal = Bristle::default();
    let whole = number(d, "Lngt").is_some_and(|v| v > 5.0);
    let of = |key: &str, normal: f32, low: f32, high: f32| {
        let v = number(d, key).map(|v| v as f32 / if whole { 100.0 } else { 1.0 });
        v.unwrap_or(normal).clamp(low, high)
    };
    let shape = number(d, "Shp ").unwrap_or(0.0) as usize;
    Bristle {
        shape: Bundle::ALL.get(shape).map_or(normal.shape, |s| s.0),
        bristles: of("Dnst", normal.bristles, 0.0, 1.0),
        length: of("Lngt", normal.length, 0.25, 5.0),
        thickness: of("thickness", normal.thickness, 0.01, 2.0),
        stiffness: of("stiffness", normal.stiffness, 0.0, 1.0),
    }
}

/// Puts the tip into `b` and gives its picture, if it is one. `Err` names a
/// picture that is not in the file.
pub(super) fn tip(
    d: &Descriptor,
    b: &mut BrushSettings,
    pictures: &Pictures,
) -> Result<Option<Arc<Mask>>, String> {
    let size = number(d, "Dmtr").unwrap_or(30.0) as f32;
    b.size = size.clamp(1.0, 5000.0);
    // The file turns the other way: up is positive.
    b.angle = 0.0 - number(d, "Angl").unwrap_or(0.0) as f32;
    b.roundness = share(d, "Rndn").unwrap_or(1.0).clamp(0.05, 1.0);
    b.flip_x = yes(d, "flipX").unwrap_or(false);
    b.flip_y = yes(d, "flipY").unwrap_or(false);
    // Without the tick the hand's speed spaces the dabs.
    let spaced = yes(d, "Intr").unwrap_or(true);
    let spacing = share(d, "Spcn").filter(|_| spaced).unwrap_or(0.25);
    b.spacing = spacing.clamp(0.01, 10.0);
    match d.class_id.as_str() {
        "sampledBrush" => {
            b.tip = TipKind::Sampled;
            let id = text(d, "sampledData").unwrap_or_default();
            let found = pictures.tips.get(&id).cloned();
            return found.map(Some).ok_or(id);
        }
        "dBrush" => {
            b.tip = TipKind::Bristle;
            b.bristle = bundle(d);
        }
        // Points that wear and sprays share one record.
        "dTips" if number(d, "dtipsType") == Some(SPRAY) => {
            b.tip = TipKind::Airbrush;
            b.hardness = share(d, "dtipsHardness").unwrap_or(0.0).clamp(0.0, 1.0);
            let of = |key: &str| share(d, key).unwrap_or(0.0).clamp(0.0, 1.0);
            b.airbrush = Airbrush {
                distortion: of("dtipsAirbrushStreakiness"),
                granularity: of("dtipsAirbrushGranularity"),
                spatter: of("dtipsAirbrushSplatSize"),
                drops: number(d, "dtipsAirbrushSplatCount").unwrap_or(0.0) as f32,
            };
        }
        "dTips" => {
            b.tip = TipKind::Erodible;
            let shape = number(d, "Shp ").unwrap_or(0.0) as usize;
            let hard = share(d, "dtipsHardness").unwrap_or(1.0);
            b.erodible = Erodible {
                shape: Point::ALL.get(shape).map_or(Point::Point, |p| p.0),
                softness: (1.0 - hard).clamp(0.0, 1.0),
            };
        }
        _ => {
            b.tip = TipKind::Round;
            b.hardness = share(d, "Hrdn").unwrap_or(1.0).clamp(0.0, 1.0);
        }
    }
    Ok(None)
}
