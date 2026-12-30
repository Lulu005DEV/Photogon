//! Blend modes that need all three channels at once.

use super::BlendMode;
use crate::color::luma;

fn lum(c: [f32; 3]) -> f32 {
    luma(c[0], c[1], c[2])
}

fn clip_color(c: [f32; 3]) -> [f32; 3] {
    let l = lum(c);
    let min = c[0].min(c[1]).min(c[2]);
    let max = c[0].max(c[1]).max(c[2]);
    let mut out = c;
    if min < 0.0 {
        out = out.map(|v| l + (v - l) * l / (l - min).max(1e-6));
    }
    if max > 1.0 {
        out = out.map(|v| l + (v - l) * (1.0 - l) / (max - l).max(1e-6));
    }
    out.map(|v| v.clamp(0.0, 1.0))
}

/// `c` made as bright as `l`, kept in range by giving up colour.
pub(crate) fn set_lum(c: [f32; 3], l: f32) -> [f32; 3] {
    let d = l - lum(c);
    clip_color(c.map(|v| v + d))
}

fn sat(c: [f32; 3]) -> f32 {
    c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2])
}

/// Rescales `c` so that max - min equals `s`, keeping channel order.
fn set_sat(c: [f32; 3], s: f32) -> [f32; 3] {
    let min = c[0].min(c[1]).min(c[2]);
    let range = sat(c);
    if range <= 0.0 {
        [0.0; 3]
    } else {
        c.map(|v| (v - min) * s / range)
    }
}

/// `None` when the mode is separable.
pub fn mix(mode: BlendMode, b: [f32; 3], s: [f32; 3]) -> Option<[f32; 3]> {
    Some(match mode {
        BlendMode::Hue => set_lum(set_sat(s, sat(b)), lum(b)),
        BlendMode::Saturation => set_lum(set_sat(b, sat(s)), lum(b)),
        BlendMode::Color => set_lum(s, lum(b)),
        BlendMode::Luminosity => set_lum(b, lum(s)),
        BlendMode::DarkerColor => {
            if lum(s) < lum(b) {
                s
            } else {
                b
            }
        }
        BlendMode::LighterColor => {
            if lum(s) > lum(b) {
                s
            } else {
                b
            }
        }
        _ => return None,
    })
}
