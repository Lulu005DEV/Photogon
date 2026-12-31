//! Bevel and emboss: the surface from `relief`, which way each pixel of it
//! faces, and a highlight and a shadow where it faces towards and away from
//! the light. A flat pixel gets neither.

use rayon::prelude::*;

use super::Scene;
use super::edge::{band, signed_distance};
use super::effect::{Effect, Paint};
use super::field::{angle, contoured};
use super::relief::Relief;
use crate::doc::{Bevel, BevelStyle, MAX_EFFECT, Outline, StrokePosition};

/// The bevel's two lights, split by where they fall.
#[derive(Default)]
pub(super) struct Lit {
    /// Over the layer: recolours its pixels.
    pub inside: Vec<Effect>,
    /// Around the layer: drawn behind it.
    pub outside: Vec<Effect>,
    /// Over the stroke, for a stroke emboss.
    pub over: Vec<Effect>,
}

/// Highlight and shadow strength, 0 to 1, for each pixel of the working area.
/// `turn` is -1 for a slope that faces the other way.
fn shading(scene: &Scene, b: &Bevel, z: &[f32], turn: f32) -> Vec<(f32, f32)> {
    let (w, h) = (scene.w(), scene.h());
    let azimuth = angle(b.angle, b.global_light, scene.light).to_radians();
    let altitude = if b.global_light {
        scene.light.altitude
    } else {
        b.altitude
    };
    let (up, along) = altitude.clamp(0.0, 90.0).to_radians().sin_cos();
    let light = [azimuth.cos() * along, -azimuth.sin() * along];
    let at = |x: usize, y: usize| z[y.min(h - 1) * w + x.min(w - 1)];
    // Where two outer slopes meet in a valley neither side is flat. A pixel at
    // the bottom is as light as the two are together, not as a level one.
    let valleys = b.style == BevelStyle::Outer;
    let sides = |before: f32, here: f32, after: f32| {
        let (down, up) = (here - before, after - here);
        match valleys && down < 0.0 && up > 0.0 {
            true => [down * turn, up * turn],
            false => [(after - before) / 2.0 * turn; 2],
        }
    };
    let one = |i: usize| {
        let (x, y) = (i % w, i / w);
        let gx = sides(at(x.saturating_sub(1), y), z[i], at(x + 1, y));
        let gy = sides(at(x, y.saturating_sub(1)), z[i], at(x, y + 1));
        let lit = |gx: f32, gy: f32| {
            let len = (gx * gx + gy * gy + 1.0).sqrt();
            (up - gx * light[0] - gy * light[1]) / len
        };
        if gx[0] == gx[1] && gy[0] == gy[1] {
            return lit(gx[0], gy[0]);
        }
        (lit(gx[0], gy[0]) + lit(gx[1], gy[0]) + lit(gx[0], gy[1]) + lit(gx[1], gy[1])) / 4.0
    };
    let mut facing: Vec<f32> = (0..z.len()).into_par_iter().map(one).collect();
    contoured(&mut facing, w, &b.gloss, b.gloss_anti_alias);
    let split = |facing: &f32| {
        let more = facing - up;
        if more > 0.0 {
            ((more / (1.0 - up).max(1e-3)).min(1.0), 0.0)
        } else {
            (0.0, (-more / up.max(1e-3)).min(1.0))
        }
    };
    facing.par_iter().map(split).collect()
}

/// The highlight and the shadow of `light`, each pixel as strong as `part`
/// says.
fn paints(scene: &Scene, b: &Bevel, light: &[(f32, f32)], part: &[f32]) -> [Effect; 2] {
    let of = |pick: fn(&(f32, f32)) -> f32| {
        let field: Vec<f32> = light.iter().zip(part).map(|(l, p)| pick(l) * p).collect();
        scene.crop(&field)
    };
    let solid =
        |field, color, strength, mode| Effect::new(field, Paint::Solid(color), strength, mode);
    [
        solid(
            of(|l| l.0),
            b.highlight_color,
            b.highlight_opacity,
            b.highlight_blend,
        ),
        solid(
            of(|l| l.1),
            b.shadow_color,
            b.shadow_opacity,
            b.shadow_blend,
        ),
    ]
}

/// The bevel as effects: its highlight and its shadow, where they fall.
pub(super) fn effects(scene: &Scene, b: &Bevel) -> Lit {
    if b.style == BevelStyle::Stroke {
        let over = on_stroke(scene, b);
        return Lit {
            over,
            ..Lit::default()
        };
    }
    let relief = Relief::new(scene, b, scene.shape);
    let mut lit = Lit::default();
    if b.style != BevelStyle::Outer {
        let light = shading(scene, b, &relief.z, 1.0);
        lit.inside = paints(scene, b, &light, scene.shape).into();
    }
    if b.style != BevelStyle::Inner {
        let turn = if b.style == BevelStyle::Pillow {
            -1.0
        } else {
            1.0
        };
        let light = shading(scene, b, &relief.z, turn);
        let w = scene.w();
        let around = scene.shape.iter().enumerate();
        let part = |(i, c): (usize, &f32)| match *c < 0.998 && relief.reaches(i, w) {
            true => 1.0,
            false => 0.0,
        };
        let around: Vec<f32> = around.map(part).collect();
        let [high, low] = paints(scene, b, &light, &around);
        lit.outside = vec![low, high];
    }
    lit
}

/// How much of the layer's strokes lies on each pixel of the working area.
fn lines(scene: &Scene, strokes: &[&Outline]) -> Vec<f32> {
    let far = signed_distance(scene.traced, scene.w(), scene.h());
    let on = |d: &f32| {
        let each = strokes.iter().map(|l| {
            let size = l.size.clamp(0.0, MAX_EFFECT);
            let (low, high) = match l.position {
                StrokePosition::Outside => (0.0, size),
                StrokePosition::Inside => (-size, 0.0),
                StrokePosition::Center => (-size / 2.0, size / 2.0),
            };
            band(*d, low, high)
        });
        each.fold(0.0, f32::max)
    };
    far.iter().map(on).collect()
}

/// A bevel of the layer's edge, seen on the strokes along it: an outer one on
/// strokes outside the layer, an inner one inside, and an emboss on both.
fn on_stroke(scene: &Scene, b: &Bevel) -> Vec<Effect> {
    let all = scene.layer.props.effects.stroke.iter();
    let strokes: Vec<_> = all.filter(|s| s.enabled).collect();
    if strokes.is_empty() {
        // Nothing to emboss without a stroke.
        return Vec::new();
    }
    let line = lines(scene, &strokes);
    let all = |p| strokes.iter().all(|s| s.position == p);
    let style = if all(StrokePosition::Outside) {
        BevelStyle::Outer
    } else if all(StrokePosition::Inside) {
        BevelStyle::Inner
    } else {
        BevelStyle::Emboss
    };
    let b = &Bevel { style, ..b.clone() };
    let relief = Relief::new(scene, b, scene.traced);
    let light = shading(scene, b, &relief.z, 1.0);
    paints(scene, b, &light, &line).into()
}
