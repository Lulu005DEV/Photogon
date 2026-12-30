//! Eyedropper, paint bucket and gradient.

use egui::Context;
use photogon_core::paint::fill;
use photogon_core::paint::mask::{fill_mask_region, gradient_mask};

use super::{Phase, Pointer, luma};
use crate::app::PhotogonApp;
use crate::color_picker::typed;

pub fn eyedropper(app: &mut PhotogonApp, p: Pointer) {
    match p.phase {
        Phase::Press => app.tools.sampled_from = Some(app.foreground),
        Phase::Drag => {}
        Phase::Release => {
            app.tools.sampled_from = None;
            return;
        }
    }
    let options = &app.tools.options;
    let color = app.tab().and_then(|t| {
        typed::sampled(
            &t.doc,
            (p.x.floor() as i32, p.y.floor() as i32),
            options.sample_size,
            options.sample_scope,
        )
    });
    if let Some(color) = color {
        // Alt picks the background color with the Eyedropper tool itself.
        if p.alt && app.tools.current == super::Tool::Eyedropper {
            app.background = color;
        } else {
            app.foreground = color;
        }
    }
}

pub fn bucket(app: &mut PhotogonApp, ctx: &Context, p: Pointer) {
    if p.phase != Phase::Press {
        return;
    }
    let seed = (p.x.floor() as i32, p.y.floor() as i32);
    let color = app.foreground;
    let opacity = app.tools.options.fill_opacity;
    let mut settings = app.tools.options.flood;
    if let Some(id) = app.tab().and_then(|t| t.mask_target()) {
        // The region comes from the picture; the paint goes on the mask.
        settings.all_layers = true;
        app.edit_job(ctx, "Fill", move |doc| {
            fill::flood_mask(doc, seed, settings)
                .is_some_and(|r| fill_mask_region(doc, id, &r, luma(color), opacity))
        });
        return;
    }
    let how = fill::PourHow {
        opacity,
        blend: app.tools.options.fill_blend,
        anti_alias: app.tools.options.fill_anti_alias,
    };
    if app.tools.options.fill_pattern {
        let Some(mut tile) = app.patterns.tile(&app.tools.options.pattern) else {
            app.status = "Paint Bucket: choose a pattern that still exists.".into();
            return;
        };
        let scale = app.tools.options.pattern_scale;
        app.edit_job(ctx, "Paint Bucket", move |doc| {
            let (Some(layer), Some(id)) = (doc.active, doc.use_pattern(&tile)) else {
                return false;
            };
            tile.id = id;
            let what = fill::Pour::Pattern(tile, scale, (0, 0));
            fill::pour_with(doc, layer, seed, &what, how, settings)
        });
        return;
    }
    app.edit_job(ctx, "Paint Bucket", move |doc| {
        doc.active.is_some_and(|id| {
            fill::pour_with(doc, id, seed, &fill::Pour::Colour(color), how, settings)
        })
    });
}

/// Where the gradient drag ends, with Shift snapping to 45°.
pub fn constrain(anchor: (f32, f32), to: (f32, f32), snap: bool) -> (f32, f32) {
    if !snap {
        return to;
    }
    let (dx, dy) = (to.0 - anchor.0, to.1 - anchor.1);
    let step = std::f32::consts::FRAC_PI_4;
    let angle = (dy.atan2(dx) / step).round() * step;
    let length = dx.hypot(dy);
    (
        anchor.0 + length * angle.cos(),
        anchor.1 + length * angle.sin(),
    )
}

/// The Gradient tool on a layer mask: the two end colours become greys.
/// (On pixels the tool works through `gradient`, with a waiting gradient.)
pub fn mask_gradient(app: &mut PhotogonApp, ctx: &Context, p: Pointer) {
    if p.phase != Phase::Release {
        return;
    }
    let a = app.tools.anchor;
    let b = constrain(a, (p.x, p.y), p.shift);
    if (b.0 - a.0).hypot(b.1 - a.1) < 1.0 {
        app.status = "Drag to set the gradient's direction and length.".into();
        return;
    }
    let Some(id) = app.tab().and_then(|t| t.mask_target()) else {
        return;
    };
    let g = super::gradient::current(app);
    let (first, last) = (g.ramp.stops.first(), g.ramp.stops.last());
    let ends = match (first, last) {
        (Some(f), Some(l)) => (luma(f.color), luma(l.color)),
        _ => (0, 255),
    };
    let (shape, opacity) = (g.shape, g.opacity);
    app.edit_job(ctx, "Gradient", move |doc| {
        gradient_mask(doc, id, shape, (a, b), ends, opacity)
    });
}
