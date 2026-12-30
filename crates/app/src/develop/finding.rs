//! The Subject and Sky masks: looking for them away from the window's own
//! thread.

use egui::Context;
use photogon_ai::{Kit, Model};
use photogon_core::develop::{FOUND_SIDE, Found, Plan, Shape, What};
use photogon_core::segment::{Image, find_sky, find_subject};
use rayon::prelude::*;

use super::masks::Kind;
use crate::app::PhotogonApp;
use crate::models::find;

/// The picture before any slider, at the size a mask is kept in.
fn seen(plan: &Plan) -> Image {
    let (w, h) = plan.source_size();
    let small = (FOUND_SIDE as f32 / w.max(h)).min(1.0);
    let side = |v: f32| ((v * small).round() as usize).max(1);
    let (sw, sh) = (side(w), side(h));
    // A few places in each pixel, so that nothing flickers in between.
    let steps = ((1.0 / small).ceil() as usize).clamp(1, 4);
    let one = |i: usize| {
        let mut sum = [0.0f32; 3];
        for k in 0..steps * steps {
            let part = |v: usize| (v as f32 + 0.5) / steps as f32;
            let x = ((i % sw) as f32 + part(k % steps)) / sw as f32;
            let y = ((i / sw) as f32 + part(k / steps)) / sh as f32;
            let c = plan.first_at([x, y]);
            (0..3).for_each(|k| sum[k] += c[k].clamp(0.0, 1.0));
        }
        sum.map(|v| v / (steps * steps) as f32)
    };
    Image::new(sw, sh, (0..sw * sh).into_par_iter().map(one).collect())
}

fn look(plan: &Plan, what: What, kit: Option<&Kit>) -> Option<Found> {
    let image = seen(plan);
    let by_model = kit.map(|kit| match what {
        What::Subject => find::subject(kit, &image),
        What::Sky => find::sky(kit, &image),
    });
    let map = match (by_model, what) {
        (Some(Ok(map)), _) => map,
        (_, What::Subject) => find_subject(&image),
        (_, What::Sky) => find_sky(&image),
    };
    Found::new(what, (image.w, image.h), &map?)
}

/// Starts looking when such a mask was asked for.
pub(super) fn pump(app: &mut PhotogonApp, ctx: &Context) {
    let Some(s) = app.develop.as_ref() else {
        return;
    };
    let Some((op, kind @ (Kind::Subject | Kind::Sky))) = s.mask.adding else {
        return;
    };
    // The question about a download, if there is one, comes first.
    if s.mask.looking || app.dialog.is_some() {
        return;
    }
    let (what, model) = match kind {
        Kind::Subject => (What::Subject, Model::Subject),
        _ => (What::Sky, Model::Object),
    };
    if app.offer_model(model, None) {
        return;
    }
    let kit = app.model(model);
    let Some(s) = app.develop.as_mut() else {
        return;
    };
    let Some(plan) = s.shots[0].plan.clone() else {
        return;
    };
    s.mask.looking = true;
    let at = s.at;
    app.jobs
        .spawn(ctx, format!("Select {}", what.name()), move || {
            let found = look(&plan, what, kit.as_deref());
            Box::new(move |app: &mut PhotogonApp| {
                let Some(s) = app.develop.as_mut() else {
                    return;
                };
                s.mask.looking = false;
                let asked = s.mask.adding.is_some_and(|a| a.1 == kind);
                // Another picture may have come up in the meantime.
                if !asked || s.at != at {
                    return;
                }
                s.mask.adding = None;
                match found {
                    Some(found) => s.add_shape(op, Shape::Found(found)),
                    None => {
                        let name = what.name().to_lowercase();
                        app.notice(format!("No {name} was found."));
                    }
                }
            })
        });
}
