//! Pass Through groups that cannot simply let everything through: ones with a
//! Fill below 100 % or with layers clipped to them. Their layers still blend
//! with the picture below, but the group then goes on as a layer of its own,
//! and adjustments in it change only what is in the group.

use super::advanced::{Ctx, blend_layer, with_fill};
use super::content::{clip_into, scale_alpha};
use super::stack::{Buffer, Job, Stack, composite};
use crate::blend::BlendMode;
use crate::doc::{Document, Layer, LayerId, LayerKind};
use crate::space::Space;

/// Whether an adjustment layer lies in the group, however deep.
fn adjusts(doc: &Document, ids: &[LayerId]) -> bool {
    ids.iter().filter_map(|&id| doc.layer(id)).any(|l| {
        l.props.visible
            && match &l.props.kind {
                LayerKind::Adjustment(_) => true,
                LayerKind::Group { children, .. } => adjusts(doc, children),
                _ => false,
            }
    })
}

/// The group as a layer: what its layers make of the picture below, with that
/// picture taken out again.
fn body<S: Space>(job: Job, children: &[LayerId], below: &[S::Px]) -> Buffer<S> {
    let mut alone = job.blank::<S>();
    composite::<S>(job, children, &mut alone);
    if adjusts(job.doc, children) {
        return alone;
    }
    let mut over = below.to_vec();
    composite::<S>(job, children, &mut over);
    for ((own, over), below) in alone.iter_mut().zip(over).zip(below) {
        let (a, under) = (own[3], below[3] * (1.0 - own[3]));
        if a <= 0.0 {
            continue;
        }
        for &c in S::COLORS {
            let seen = over[c] * over[3] - below[c] * under;
            own[c] = (seen / a).clamp(0.0, over[c].max(1.0));
        }
    }
    alone
}

pub(super) fn draw<S: Space>(job: Job, group: &Layer, clipped: &[LayerId], (acc, start): Stack<S>) {
    let LayerKind::Group { children, .. } = &group.props.kind else {
        return;
    };
    let mut own = body::<S>(job, children, acc);
    scale_alpha(job.doc.canvas(), group, job.rect, &mut own);
    clip_into::<S>(job, clipped, &mut own);
    let ctx = Ctx::<S>::of(group, BlendMode::Normal, start);
    let cover = with_fill(&mut own, ctx.adv.fill);
    blend_layer::<S>(acc, &own, &cover, job.rect, &ctx);
}
