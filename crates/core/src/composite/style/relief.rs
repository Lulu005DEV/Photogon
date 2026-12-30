//! The surface a bevel is lit on: a height for every pixel, from how far it
//! is from the layer's edge, the profile contour and the texture. A smooth
//! bevel is the layer's shape made soft; a chiseled one rises evenly from the
//! edge. (How large and how steep Photoshop makes them was measured by the
//! PhotoCraft project, see NOTICE.md, and checked on files made in Photoshop.)

use super::Scene;
use super::edge::signed_distance;
use super::field::ready_for_contour;
use super::tent::tent;
use crate::doc::{Bevel, BevelStyle, BevelTechnique, Contour, MAX_EFFECT};

/// Pixels a texture at 100% stands up from black to white.
const TEXTURE: f32 = 3.0;
/// Below this a pixel is not on the slope.
const FLAT: f32 = 1e-5;
/// Steps of the table a contour is looked up in.
const STEPS: usize = 4096;

pub(super) struct Relief {
    /// Heights over the whole working area, in pixels.
    pub z: Vec<f32>,
    /// How much of the way up the slope each pixel is.
    risen: Vec<f32>,
    /// Whether the slope takes in the first pixel beyond it.
    wider: bool,
}

/// The slope's profile, looked up by height.
struct Profile(Vec<f32>);

impl Profile {
    /// Over the whole bevel runs one profile, which crosses the layer's edge
    /// in its middle: an outer bevel climbs its lower half and an inner one
    /// its upper half. Range is the part of it the contour takes up, from the
    /// far end of the slope.
    fn new(b: &Bevel) -> Self {
        let contour = b.contour.ready();
        let both = matches!(b.style, BevelStyle::Emboss | BevelStyle::Pillow);
        let (outer, half) = (
            b.style == BevelStyle::Outer,
            b.technique != BevelTechnique::Smooth,
        );
        let part = (b.contour_range / 100.0).clamp(1.0 / 255.0, 1.0);
        let first = contour.eval(0.0);
        let steep = (contour.eval(1.0 / STEPS as f32) - first) * STEPS as f32;
        let steep = steep.clamp(-64.0, 64.0);
        let at = |v: f32| {
            if both {
                return contour.eval(v);
            }
            let whole = match (half, outer) {
                (false, _) => v,
                (true, true) => v / 2.0,
                (true, false) => 0.5 + v / 2.0,
            };
            let along = if outer {
                whole / part
            } else {
                1.0 - (1.0 - whole) / part
            };
            let y = if along < 0.0 {
                first + steep * along
            } else {
                contour.eval(along.min(1.0))
            };
            if half { 2.0 * y } else { y }
        };
        let foot = if both || outer { 0.0 } else { at(0.0) };
        Self(
            (0..=STEPS)
                .map(|i| at(i as f32 / STEPS as f32) - foot)
                .collect(),
        )
    }

    fn at(&self, v: f32) -> f32 {
        between(&self.0, v)
    }
}

/// A table read between its steps.
pub(super) fn between(table: &[f32], v: f32) -> f32 {
    let last = table.len() - 1;
    let x = v.clamp(0.0, 1.0) * last as f32;
    let i = (x as usize).min(last - 1);
    table[i] + (table[i + 1] - table[i]) * (x - i as f32)
}

/// A contour as such a table, or nothing for a straight one.
pub(super) fn table_of(contour: &Contour) -> Option<Vec<f32>> {
    let ready = (!contour.is_linear()).then(|| contour.ready())?;
    Some(
        (0..=STEPS)
            .map(|i| ready.eval(i as f32 / STEPS as f32))
            .collect(),
    )
}

/// How far up a chiseled slope a pixel is that lies `d` inside the edge.
fn ramp(style: BevelStyle, size: f32, d: f32, soft: bool) -> f32 {
    let steps = size + 1.0;
    let top = (size + 2.0) / steps;
    match style {
        BevelStyle::Outer if d >= 0.0 => top,
        BevelStyle::Outer if soft => 1.0 - ((0.5 - d) / steps).clamp(0.0, 1.0),
        BevelStyle::Outer => ((size + 1.5 + d) / steps).clamp(0.0, top),
        // Two pixels longer than its size; the soft kind takes one of them as
        // a step up at the edge.
        BevelStyle::Emboss | BevelStyle::Pillow => {
            let below = match (soft, d > 0.0) {
                (false, _) | (true, true) => size / 2.0 + 1.5,
                (true, false) => size / 2.0 + 0.5,
            };
            ((d + below) / (size + 2.0)).clamp(0.0, 1.0)
        }
        _ if d <= 0.0 => 0.0,
        _ if soft => ((d + 1.5) / steps).min(top),
        _ => ((d + 0.5) / steps).min(1.0),
    }
}

impl Relief {
    pub fn new(scene: &Scene, b: &Bevel, shape: &[f32]) -> Self {
        let (w, h) = (scene.w(), scene.h());
        let size = b.size.clamp(1.0, MAX_EFFECT);
        let both = matches!(b.style, BevelStyle::Emboss | BevelStyle::Pillow);
        // Half of an emboss lies on each side of the edge.
        let wide = if both { (size / 2.0).ceil() } else { size };
        let smooth = b.technique == BevelTechnique::Smooth;
        let mut risen = if smooth {
            let mut soft = shape.to_vec();
            tent(&mut soft, w, h, wide);
            soft
        } else {
            let soft = b.technique == BevelTechnique::ChiselSoft;
            let far = signed_distance(shape, w, h).into_iter();
            far.map(|d| ramp(b.style, size, -d, soft)).collect()
        };
        if b.contour_on {
            ready_for_contour(&mut risen, w, &b.contour, b.contour_anti_alias);
            let profile = Profile::new(b);
            risen.iter_mut().for_each(|v| *v = profile.at(*v));
        }
        let soften = b.soften.clamp(0.0, MAX_EFFECT);
        if soften >= 1.0 {
            tent(&mut risen, w, h, soften);
        }
        let depth = b.depth.clamp(0.0, 1000.0) / 100.0 * if b.up { 1.0 } else { -1.0 };
        let steep = depth * if smooth { wide } else { size / 2.0 };
        let mut z: Vec<f32> = risen.iter().map(|v| v * steep).collect();
        emboss_texture(scene, b, soften, &mut z);
        Self {
            z,
            risen,
            wider: both || !smooth,
        }
    }

    /// Whether the slope reaches pixel `i` of a working area `w` wide.
    pub fn reaches(&self, i: usize, w: usize) -> bool {
        let on = |i: usize| self.risen.get(i).is_some_and(|v| *v > FLAT);
        let beside = || {
            let x = i % w;
            (x > 0 && on(i - 1))
                || (x + 1 < w && on(i + 1))
                || i.checked_sub(w).is_some_and(on)
                || on(i + w)
        };
        on(i) || (self.wider && beside())
    }
}

/// Adds the texture's pattern, light parts up.
fn emboss_texture(scene: &Scene, b: &Bevel, soften: f32, field: &mut [f32]) {
    let Some(t) = b.texture.as_ref().filter(|t| t.enabled) else {
        return;
    };
    let patterns = &scene.doc.extras.patterns;
    let turned = t.invert == b.up;
    let up = t.depth.clamp(-1000.0, 1000.0) / 100.0 * TEXTURE * if turned { -1.0 } else { 1.0 };
    let mut bumps: Vec<f32> = t
        .pattern
        .render(patterns, scene.wide, scene.bounds)
        .iter()
        .map(|p| (0.299 * p[0] + 0.587 * p[1] + 0.114 * p[2]) * p[3])
        .collect();
    if soften >= 1.0 {
        tent(&mut bumps, scene.w(), scene.h(), soften);
    }
    for (v, bump) in field.iter_mut().zip(bumps) {
        *v += bump * up;
    }
}
