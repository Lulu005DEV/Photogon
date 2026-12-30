//! Walks a layer list bottom-up, blending each layer into an accumulator.

use super::advanced::{Ctx, blend_layer, with_fill};
use super::content::{adjust_and_clips, clipped_body, scale_alpha};
use super::mix::lerp;
use super::options;
use super::passing;
use super::style::{self, Scene};
use crate::blend::BlendMode;
use crate::doc::{Document, Knockout, Layer, LayerId, LayerKind};
use crate::geom::IRect;
use crate::space::{Own, Space};

/// The pixels of a space.
pub(super) type Buffer<S> = Vec<<S as Space>::Px>;

/// What everything that is drawn needs: the document, the way from the colors
/// of its settings to its own values, and the rectangle.
#[derive(Clone, Copy)]
pub(super) struct Job<'a> {
    pub doc: &'a Document,
    pub own: &'a Own,
    pub rect: IRect,
}

impl Job<'_> {
    pub fn at(self, rect: IRect) -> Self {
        Self { rect, ..self }
    }

    /// Nothing at all, as large as the rectangle.
    pub fn blank<S: Space>(self) -> Buffer<S> {
        vec![S::Px::default(); self.rect.area()]
    }
}

pub(super) fn composite<S: Space>(job: Job, ids: &[LayerId], acc: &mut [S::Px]) {
    let doc = job.doc;
    // A shallow knockout cuts down to the stack as it was before this list.
    let knocks = ids.iter().any(|&id| {
        doc.layer(id)
            .is_some_and(|l| l.props.advanced.knockout == Knockout::Shallow)
    });
    let start: Option<Buffer<S>> = knocks.then(|| acc.to_vec());
    let start = start.as_deref();
    let mut i = 0;
    while i < ids.len() {
        // Layers clipped to this one follow it directly.
        let run = ids[i + 1..]
            .iter()
            .take_while(|&&c| doc.layer(c).is_some_and(|l| l.props.clipped))
            .count();
        let (id, clipped) = (ids[i], &ids[i + 1..i + 1 + run]);
        i += 1 + run;
        let Some(layer) = doc.layer(id) else {
            continue;
        };
        // Hiding the base also hides what is clipped to it.
        if !layer.props.visible || layer.props.opacity <= 0.0 {
            continue;
        }
        let deep = layer.props.advanced.knockout == Knockout::Deep;
        let floor = if deep {
            floor::<S>(job, layer.id)
        } else {
            None
        };
        let start = if deep { floor.as_deref() } else { start };
        draw::<S>(job, layer, clipped, (acc, start));
    }
}

/// What a deep knockout cuts down to: the Background, or nothing if there is
/// none. A group that blends as one layer keeps the cut to itself.
fn floor<S: Space>(job: Job, of: LayerId) -> Option<Buffer<S>> {
    let doc = job.doc;
    let mut up = doc.parent_of(of);
    while let Some(group) = up.and_then(|id| doc.layer(id)) {
        let props = &group.props;
        let open = props.blend == BlendMode::PassThrough && props.artboard.is_none();
        if !open || props.effects.any_enabled() {
            return None;
        }
        up = doc.parent_of(group.id);
    }
    let id = doc.background().filter(|&b| b != of)?;
    let visible = doc.layer(id).is_some_and(|l| l.props.visible);
    let mut out = job.blank::<S>();
    if visible {
        composite::<S>(job, &[id], &mut out);
    }
    Some(out)
}

/// The stack being built, and what a knockout in it cuts down to.
pub(super) type Stack<'a, S> = (&'a mut [<S as Space>::Px], Option<&'a [<S as Space>::Px]>);

fn draw<S: Space>(job: Job, layer: &Layer, clipped: &[LayerId], (acc, start): Stack<S>) {
    match &layer.props.kind {
        LayerKind::Adjustment(settings) => {
            adjust_and_clips::<S>(job, (layer, settings), clipped, acc);
        }
        LayerKind::Group { .. }
            if layer.props.blend == BlendMode::PassThrough
                && (!clipped.is_empty() || layer.props.advanced.fill < 1.0)
                && !layer.props.effects.any_enabled()
                && layer.props.artboard.is_none() =>
        {
            passing::draw::<S>(job, layer, clipped, (acc, start));
        }
        // A style makes a group blend as one flattened layer, never pass through.
        LayerKind::Group { children, .. }
            if clipped.is_empty()
                && !layer.props.effects.any_enabled()
                && layer.props.artboard.is_none() =>
        {
            group::<S>(job, layer, children, (acc, start));
        }
        _ => pixels::<S>(job, layer, clipped, (acc, start)),
    }
}

fn pixels<S: Space>(job: Job, layer: &Layer, clipped: &[LayerId], (acc, start): Stack<S>) {
    let (doc, rect) = (job.doc, job.rect);
    let adv = layer.props.advanced;
    let styled = layer.props.effects.any_enabled();
    // Groups and fills are not limited to the tiles of a pixel plane, and
    // neither is a style that fills the whole layer.
    let bounded = !layer.is_group() && !matches!(layer.props.kind, LayerKind::Fill(_));
    if bounded && (adv.transparency_shapes || !styled) {
        let (dx, dy) = layer.props.offset;
        let margin = layer.props.effects.margin();
        let reach = layer.pixels.tile_bounds().translate(dx, dy).inflate(margin);
        if reach.intersect(rect).is_empty() {
            return;
        }
    }
    if styled && let Some((bare, hiding)) = options::masks_apart(layer) {
        // The effects are drawn as if there were no mask, which then hides
        // them along with the layer.
        let before = acc.to_vec();
        pixels::<S>(job, &bare, clipped, (&mut *acc, start));
        let mask = hiding.mask_on(Some(doc.canvas()), rect);
        for (i, (a, b)) in acc.iter_mut().zip(before).enumerate() {
            let t = mask.as_ref().map_or(1.0, |m| f32::from(m[i]) / 255.0);
            *a = lerp(b, *a, t);
        }
        return;
    }
    let together = adv.clipped_group || clipped.is_empty() || options::covers_clips(layer);
    let mut body = clipped_body::<S>(job, layer, if together { clipped } else { &[] });
    let mode = match layer.props.blend {
        BlendMode::PassThrough => BlendMode::Normal,
        other => other,
    };
    let ctx = Ctx::<S>::of(layer, mode, start);
    if !styled && !together {
        return options::base_and_clips::<S>(job, layer, clipped, (&ctx, body), acc);
    }
    if !styled {
        let mask = layer.mask_on(Some(doc.canvas()), rect);
        let ctx = ctx.unshaped(&body, mask.as_deref());
        let cover = with_fill(&mut body, ctx.adv.fill);
        blend_layer::<S>(acc, &body, &cover, rect, &ctx);
    } else {
        let wide = rect.inflate(layer.props.effects.margin());
        let shape = options::shape::<S>(job.at(wide), layer);
        let outline = options::outline(job.at(wide), layer);
        let scene = Scene {
            doc,
            own: job.own,
            layer,
            shape: &shape,
            traced: outline.as_deref().unwrap_or(&shape),
            wide,
            rect,
            bounds: doc.content_bounds(layer.id),
            light: doc.extras.light,
        };
        style::draw::<S>(&scene, body, (&ctx, &mut *acc));
    }
    if !together {
        options::clip_apart::<S>(job, layer, clipped, acc);
    }
}

fn group<S: Space>(job: Job, layer: &Layer, children: &[LayerId], (acc, start): Stack<S>) {
    let (doc, rect) = (job.doc, job.rect);
    if layer.props.blend == BlendMode::PassThrough {
        let opacity = layer.props.opacity;
        let mut inner = acc.to_vec();
        composite::<S>(job, children, &mut inner);
        let mask = layer.mask_on(Some(doc.canvas()), rect);
        for (i, (a, b)) in acc.iter_mut().zip(inner).enumerate() {
            let t = mask.as_ref().map_or(1.0, |m| f32::from(m[i]) / 255.0);
            *a = lerp(*a, b, opacity * t);
        }
    } else {
        let mut inner = job.blank::<S>();
        composite::<S>(job, children, &mut inner);
        scale_alpha(doc.canvas(), layer, rect, &mut inner);
        let ctx = Ctx::<S>::of(layer, layer.props.blend, start);
        let cover = with_fill(&mut inner, ctx.adv.fill);
        blend_layer::<S>(acc, &inner, &cover, rect, &ctx);
    }
}
