//! Object Selection: a box or a loose line around an object, or a click on
//! one, and it is cut out of its surroundings. It uses a trained model if
//! there is one, and color and edges otherwise.

use egui::Context;
use photogon_ai::{Map, Model};
use photogon_core::segment::{Image, cut_out_box};
use photogon_core::select::{Coverage, SelectOp};
use photogon_core::{Document, IRect};

use super::quick::unit_coverage;
use super::selecting::{SelectDrag, commit_coverage_notes, operation};
use super::{Phase, Pointer};
use crate::app::PhotogonApp;
use crate::models::{edge, find};
use around::{bounds, inside, is_little};

mod around;

/// What the user drew.
struct Marked {
    /// Left, top, right and bottom.
    area: [f32; 4],
    /// A point on the object.
    on: Option<(f32, f32)>,
    /// The line around it.
    line: Vec<(f32, f32)>,
    /// What the finder showed.
    shown: Option<Map>,
}

pub fn pointer(app: &mut PhotogonApp, ctx: &Context, p: Pointer) {
    match p.phase {
        Phase::Press => {
            if app.offer_model(Model::Object, None) {
                return;
            }
            let op = operation(app, p).0;
            app.tools.select = Some(SelectDrag::plain(op));
            if app.tools.options.pick.object_lasso {
                app.tools.points = vec![(p.x, p.y)];
            }
        }
        Phase::Drag => drag(app, p),
        Phase::Release => {
            drag(app, p);
            release(app, ctx, p);
        }
    }
}

fn corners(app: &PhotogonApp, p: Pointer) -> IRect {
    let anchor = app.tools.anchor;
    let whole = |v: f32| v.round() as i32;
    IRect::from_corners(whole(anchor.0), whole(anchor.1), whole(p.x), whole(p.y))
}

fn drag(app: &mut PhotogonApp, p: Pointer) {
    if app.tools.select.is_none() {
        return;
    }
    if app.tools.options.pick.object_lasso {
        app.tools.points.push((p.x, p.y));
        return;
    }
    let rect = corners(app, p);
    if let Some(state) = &mut app.tools.select {
        state.rect = rect;
    }
}

fn release(app: &mut PhotogonApp, ctx: &Context, p: Pointer) {
    let line = std::mem::take(&mut app.tools.points);
    let Some(state) = app.tools.select.take() else {
        return;
    };
    let canvas = app.tab().map_or(IRect::EMPTY, |t| t.doc.canvas());
    let rect = match app.tools.options.pick.object_lasso {
        true => bounds(&line, canvas),
        false => state.rect.intersect(canvas),
    };
    if rect.w >= 4 && rect.h >= 4 {
        let area = [rect.x, rect.y, rect.right(), rect.bottom()].map(|v| v as f32);
        let on = None;
        let shown = None;
        return cut_out(
            app,
            ctx,
            state.op,
            Marked {
                area,
                on,
                line,
                shown,
            },
        );
    }
    // A click takes what the finder shows.
    let at = (p.x, p.y);
    match app.object_at(at) {
        Some((area, map)) => {
            app.take_object(at);
            let marked = Marked {
                area,
                on: Some(at),
                line: Vec::new(),
                shown: Some(map),
            };
            cut_out(app, ctx, state.op, marked);
        }
        None if app.is_looking_for_objects() => {
            app.status = "Object Selection is still looking at the picture.".into();
        }
        None if app.found_no_object() => {
            app.status = "Object Selection: nothing stands out here.".into();
        }
        None => app.status = "Object Selection: drag a box around the object.".into(),
    }
}

const BETTER: &str = "The Object Selection model finds things much better. You can download it \
                      in Preferences > Image Processing.";

/// Selects the object that was marked.
fn cut_out(app: &mut PhotogonApp, ctx: &Context, op: SelectOp, m: Marked) {
    let kit = app.model(Model::Object);
    let without = kit.is_none() && app.models.store().is_some() && app.settings.models.on;
    let o = app.tools.options.pick;
    commit_coverage_notes(app, ctx, "Object selection", op, move |doc: &Document| {
        let canvas = doc.canvas();
        let image = match o.object_all_layers {
            true => Image::from_doc(doc, canvas),
            false => Image::from_active(doc, canvas),
        };
        let mut notes = Vec::new();
        let found = kit.map(|kit| find::in_box(&kit, &image, m.area, m.on));
        let mask = match found {
            Some(Ok(mask)) => Some(mask),
            other => {
                notes.extend(
                    other
                        .and_then(Result::err)
                        .map(|e| find::instead(&e.to_string())),
                );
                let [x, y, right, bottom] = m.area.map(|v| v.max(0.0) as usize);
                let mask = cut_out_box(&image, (x, y, right - x, bottom - y));
                if without
                    && mask
                        .as_ref()
                        .is_some_and(|found| is_little(found, image.w, m.area))
                {
                    notes.push(BETTER.into());
                }
                mask
            }
        };
        let Some(mut mask) = mask else {
            return (Coverage::empty(), notes);
        };
        if let Some(shown) = m.shown.filter(|s| !edge::agree(&mask, image.w, s)) {
            // A closer look found something else than what was clicked.
            mask = edge::enlarged(&image, &shown);
        }
        inside(&mut mask, &m.line, canvas);
        if o.object_hard {
            mask.iter_mut()
                .for_each(|v| *v = if *v >= 0.5 { 1.0 } else { 0.0 });
        }
        (unit_coverage(canvas, &mask), notes)
    });
}
