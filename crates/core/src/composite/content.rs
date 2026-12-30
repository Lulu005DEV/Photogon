//! What one layer looks like on its own: pixels, masks, clipping, adjustments.

use super::advanced::{Ctx, blend_layer, with_fill};
use super::mix::lerp;
use super::stack::{Buffer, Job, composite};
use crate::adjust::Adjustment;
use crate::blend::BlendMode;
use crate::color::to_f32;
use crate::depth::Depth;
use crate::doc::{Artboard, Knockout, Layer, LayerId, LayerKind};
use crate::geom::IRect;
use crate::space::{Change, Pixel, Space};

/// Multiplies alpha by the layer's mask.
pub(super) fn scale_alpha<P: Pixel>(canvas: IRect, layer: &Layer, rect: IRect, buffer: &mut [P]) {
    if let Some(mask) = layer.mask_on(Some(canvas), rect) {
        for (p, m) in buffer.iter_mut().zip(mask) {
            p[3] *= f32::from(m) / 255.0;
        }
    }
}

/// The masked pixels of a layer or group, before opacity and blend mode.
pub(super) fn content<S: Space>(job: Job, layer: &Layer) -> Buffer<S> {
    let (doc, rect) = (job.doc, job.rect);
    let mut out = match &layer.props.kind {
        LayerKind::Group { children, .. } => {
            let mut inner = job.blank::<S>();
            composite::<S>(job, children, &mut inner);
            if let Some(board) = &layer.props.artboard {
                trim_to_artboard::<S>(&mut inner, job, board);
            }
            inner
        }
        LayerKind::Fill(fill) => {
            let canvas = doc.canvas();
            let mut out = fill.render_own::<S>(job.own, &doc.extras.patterns, rect, canvas);
            // With a mask, the mask says how far it goes.
            if layer.mask.is_none() && canvas.intersect(rect) != rect {
                cut_outside(&mut out, rect, canvas);
            }
            out
        }
        _ => {
            let (dx, dy) = layer.props.offset;
            S::read(&layer.pixels, rect.translate(-dx, -dy))
        }
    };
    scale_alpha(doc.canvas(), layer, rect, &mut out);
    out
}

/// A layer with the layers clipped to it painted inside its shape.
pub(super) fn clipped_body<S: Space>(job: Job, base: &Layer, clipped: &[LayerId]) -> Buffer<S> {
    let mut out = content::<S>(job, base);
    let line = under_the_line(job, base, clipped);
    let whole = line.is_some().then(|| out.clone());
    if let Some((inside, _)) = &line {
        out = content::<S>(job, inside);
    }
    clip_into::<S>(job, clipped, &mut out);
    if let (Some((_, line)), Some(whole)) = (line, whole) {
        let line = content::<S>(job, &line);
        for ((p, l), w) in out.iter_mut().zip(line).zip(whole) {
            *p = S::over(*p, l, BlendMode::Normal, 1.0);
            // Where both end in the same pixel it is not covered twice.
            p[3] = w[3];
        }
    }
    out
}

/// A shape that has a line, as one layer without it and one with only that:
/// what is clipped to the shape does not cover its line.
fn under_the_line(job: Job, base: &Layer, clipped: &[LayerId]) -> Option<(Layer, Layer)> {
    let LayerKind::Shape(spec) = &base.props.kind else {
        return None;
    };
    let seen = |id: &LayerId| job.doc.layer(*id).is_some_and(|l| l.props.visible);
    if !clipped.iter().any(seen) {
        return None;
    }
    let (inside, line) = crate::vector::parts(job.doc, spec)?;
    let with = |pixels| Layer {
        pixels,
        ..base.clone()
    };
    Some((with(inside), with(line)))
}

/// Paints layers clipped to `out` into it, inside its shape.
pub(super) fn clip_into<S: Space>(job: Job, clipped: &[LayerId], out: &mut Buffer<S>) {
    let (doc, rect) = (job.doc, job.rect);
    for layer in clipped.iter().filter_map(|&c| doc.layer(c)) {
        let props = &layer.props;
        if !props.visible || props.opacity <= 0.0 {
            continue;
        }
        if let LayerKind::Adjustment(settings) = &props.kind {
            adjust::<S>(job, layer, settings, out);
            continue;
        }
        let alpha: Vec<f32> = out.iter().map(|p| p[3]).collect();
        // Blend as if the base were solid, then give it back its own alpha.
        for p in out.iter_mut() {
            p[3] = 1.0;
        }
        if props.effects.any_enabled() && props.advanced.knockout == Knockout::None {
            // Drawn with its effects, as it would be on a solid picture.
            composite::<S>(job, &[layer.id], out);
            for (p, a) in out.iter_mut().zip(alpha) {
                p[3] = a;
            }
            continue;
        }
        let mode = match props.blend {
            BlendMode::PassThrough => BlendMode::Normal,
            other => other,
        };
        let ctx = Ctx::<S>::of(layer, mode, None).without_knockout();
        let mut source = content::<S>(job, layer);
        let mask = layer.mask_on(Some(job.doc.canvas()), rect);
        let ctx = ctx.unshaped(&source, mask.as_deref());
        let cover = with_fill(&mut source, ctx.adv.fill);
        blend_layer::<S>(out, &source, &cover, rect, &ctx);
        for (p, a) in out.iter_mut().zip(alpha) {
            p[3] = a;
        }
    }
}

/// An adjustment layer and the layers clipped to it. They lie on what it
/// adjusted, where there is something and where its mask lets them.
pub(super) fn adjust_and_clips<S: Space>(
    job: Job,
    (layer, settings): (&Layer, &Adjustment),
    clipped: &[LayerId],
    buffer: &mut [S::Px],
) {
    adjust::<S>(job, layer, settings, buffer);
    if clipped.is_empty() {
        return;
    }
    let mut with = buffer.to_vec();
    clip_into::<S>(job, clipped, &mut with);
    let mask = layer.mask_on(Some(job.doc.canvas()), job.rect);
    for (i, (p, new)) in buffer.iter_mut().zip(with).enumerate() {
        let t = mask.as_ref().map_or(1.0, |m| f32::from(m[i]) / 255.0);
        *p = lerp(*p, new, t * layer.props.opacity);
    }
}

/// Applies an adjustment layer to what is already in `buffer`.
pub(super) fn adjust<S: Space>(
    job: Job,
    layer: &Layer,
    settings: &Adjustment,
    buffer: &mut [S::Px],
) {
    let (doc, rect) = (job.doc, job.rect);
    if !doc.info.mode.has_adjustment(settings) {
        return;
    }
    let mapper = S::mapper(settings, job.own);
    let mask = layer.mask_on(Some(doc.canvas()), rect);
    // Only 32-bit pictures hold values beyond black and white.
    let wide = doc.depth == Depth::Float;
    let (opacity, mode) = (layer.props.opacity, layer.props.blend);
    let whole = S::whole(settings, job.own, rect, buffer);
    for (i, pixel) in buffer.iter_mut().enumerate() {
        if pixel[3] <= 0.0 {
            continue;
        }
        let t = opacity * mask.as_ref().map_or(1.0, |m| f32::from(m[i]) / 255.0);
        if t <= 0.0 {
            continue;
        }
        let mut changed = match &whole {
            Some(all) => all[i],
            None => mapper.map(*pixel),
        };
        if !wide {
            changed = S::Px::each(|i| changed[i].clamp(0.0, 1.0));
        }
        let alpha = pixel[3];
        changed[3] = t;
        pixel[3] = 1.0;
        *pixel = S::over(*pixel, changed, mode, 1.0);
        pixel[3] = alpha;
    }
}

/// A fill covers the canvas and nothing beyond it, so styles see its edge.
fn cut_outside<P: Pixel>(pixels: &mut [P], rect: IRect, canvas: IRect) {
    let w = rect.w.max(1) as usize;
    for (i, p) in pixels.iter_mut().enumerate() {
        let (x, y) = (rect.x + (i % w) as i32, rect.y + (i / w) as i32);
        if x < canvas.x || y < canvas.y || x >= canvas.right() || y >= canvas.bottom() {
            *p = P::default();
        }
    }
}

/// An artboard shows its contents over its background, and nothing outside it.
fn trim_to_artboard<S: Space>(pixels: &mut [S::Px], job: Job, board: &Artboard) {
    let rect = job.rect;
    let (area, w) = (board.rect(), rect.w.max(1) as usize);
    let back = board
        .background
        .map(|c| S::own(job.own, vec![to_f32(c)])[0]);
    for (i, p) in pixels.iter_mut().enumerate() {
        let (x, y) = (rect.x + (i % w) as i32, rect.y + (i / w) as i32);
        let inside = x >= area.x && y >= area.y && x < area.right() && y < area.bottom();
        *p = match (inside, back) {
            (false, _) => S::Px::default(),
            (true, Some(back)) => S::over(back, *p, BlendMode::Normal, 1.0),
            (true, None) => *p,
        };
    }
}
