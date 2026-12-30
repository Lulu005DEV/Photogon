//! One effect's contribution to a layer.

use crate::blend::{BlendMode, weakens};
use crate::color::{Rgba8, to_f32};
use crate::composite::mix::lerp;
use crate::depth::Px;
use crate::fill::GradientFill;
use crate::geom::IRect;
use crate::space::{Own, Space};

/// Where an effect's colour comes from.
#[derive(Clone)]
pub(super) enum Paint {
    Solid(Rgba8),
    /// One colour per pixel; its alpha shapes the effect too.
    Each(Vec<Px>),
    /// A gradient over the rectangle being drawn, laid out in the second one.
    Gradient(Box<GradientFill>, IRect, IRect),
    /// A place along a gradient per pixel.
    Table(Box<GradientFill>, Vec<f32>),
}

/// A field of weights over the rectangle being drawn, a colour for it, how
/// strongly it shows (the effect's opacity) and how it blends.
#[derive(Clone)]
pub(super) struct Effect {
    pub field: Vec<f32>,
    pub paint: Paint,
    pub strength: f32,
    pub mode: BlendMode,
    /// One of several strokes. They do not blend with each other: where one
    /// lies over another it blends with what was there before all of them.
    pub apart: bool,
}

/// An effect of its own blend mode over what lay there before others of its
/// kind, in place of as much of them as it covers.
pub(super) fn in_place_of<S: Space>(now: S::Px, ground: S::Px, e: S::Px, mode: BlendMode) -> S::Px {
    let (mut whole, t) = (e, e[3]);
    whole[3] = 1.0;
    lerp(now, S::over(ground, whole, mode, 1.0), t)
}

impl Effect {
    pub fn new(field: Vec<f32>, paint: Paint, strength: f32, mode: BlendMode) -> Self {
        Self {
            field,
            paint,
            strength,
            mode,
            apart: false,
        }
    }

    /// What counts as Fill where the effect is `t` strong: in some modes it is
    /// its color that a weak effect weakens, as Fill does with a layer.
    pub fn fill(&self, t: f32) -> f32 {
        if weakens(self.mode) { t } else { 1.0 }
    }

    /// The effect weakened to the share `kept` of each pixel.
    pub fn kept(&self, kept: &[f32]) -> Self {
        let field = self.field.iter().zip(kept).map(|(a, k)| a * k).collect();
        Self {
            field,
            ..self.clone()
        }
    }

    /// Straight-alpha pixels with the field folded into their alpha.
    pub fn colors<S: Space>(&self, own: &Own) -> Vec<S::Px> {
        let faded = |p: S::Px, a: f32| {
            let mut p = p;
            p[3] *= a;
            p
        };
        let each = match &self.paint {
            Paint::Solid(color) => {
                let c = S::own(own, vec![to_f32(*color)])[0];
                return self.field.iter().map(|&a| faded(c, a)).collect();
            }
            Paint::Each(px) => S::own(own, px.clone()),
            Paint::Gradient(g, rect, bounds) => g.render_own::<S>(own, *rect, *bounds),
            Paint::Table(ramp, at) => {
                let table = ramp.ramp.table_own::<S>(own);
                let last = (table.len() - 1) as f32;
                let pick = |v: &f32| table[(v.clamp(0.0, 1.0) * last).round() as usize];
                at.iter().map(pick).collect()
            }
        };
        let both = self.field.iter().zip(each);
        both.map(|(&a, p)| faded(p, a)).collect()
    }

    /// Recolours `body` where the effect lies, leaving its alpha alone, and
    /// returns how little of each pixel's shape the effect left uncovered.
    pub fn paint_into<S: Space>(
        &self,
        own: &Own,
        cover: &[f32],
        body: &mut [S::Px],
        (keep, ground): (&mut [f32], Option<&[S::Px]>),
    ) {
        for (i, mut c) in self.colors::<S>(own).into_iter().enumerate() {
            // The field stops at the shape; within it the effect is whole.
            let t = (c[3] / cover[i].max(1e-6)).min(1.0) * self.strength;
            if t <= 0.0 {
                continue;
            }
            let mut p = body[i];
            let alpha = p[3];
            (p[3], c[3]) = (1.0, t);
            body[i] = match ground {
                Some(ground) => {
                    let mut under = ground[i];
                    under[3] = 1.0;
                    in_place_of::<S>(p, under, c, self.mode)
                }
                None => S::over(p, c, self.mode, self.fill(t)),
            };
            body[i][3] = alpha;
            keep[i] *= 1.0 - t;
        }
    }
}
