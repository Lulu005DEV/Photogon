//! Object Selection: a box or a loose line around an object, or a click on
//! one, and it is cut out of its surroundings. It uses a trained model if
//! there is one, and color and edges otherwise.

use egui::Context;
use photogon_ai::{Map, Model};
use photogon_core::segment::{Image, cut_out_box};
use photogon_core::select::{self, Coverage, SelectOp};
use photogon_core::{Document, IRect};

use super::quick::unit_coverage;
use super::selecting::{SelectDrag, commit_coverage_notes, operation};
use super::{Phase, Pointer};
use crate::app::PhotogonApp;
use crate::models::{edge, find};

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

/// The box around a line, cut to the canvas.
fn bounds(line: &[(f32, f32)], canvas: IRect) -> IRect {
    let low = line
        .iter()
        .fold((f32::MAX, f32::MAX), |a, p| (a.0.min(p.0), a.1.min(p.1)));
    let high = line
        .iter()
        .fold((f32::MIN, f32::MIN), |a, p| (a.0.max(p.0), a.1.max(p.1)));
    if line.is_empty() {
        return IRect::EMPTY;
    }
    let (x, y) = (low.0.floor() as i32, low.1.floor() as i32);
    IRect::from_corners(x, y, high.0.ceil() as i32, high.1.ceil() as i32).intersect(canvas)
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

/// Leaves out what lies outside of the line. The line is loose, so a little
/// around it still counts.
fn inside(mask: &mut [f32], line: &[(f32, f32)], canvas: IRect) {
    if line.len() < 3 {
        return;
    }
    let count = line.len() as f32;
    let sum = line.iter().fold((0.0, 0.0), |a, p| (a.0 + p.0, a.1 + p.1));
    let middle = (sum.0 / count, sum.1 / count);
    let wider = |p: &(f32, f32)| {
        let far = |c: f32, m: f32| m + (c - m) * 1.08;
        (far(p.0, middle.0), far(p.1, middle.1))
    };
    let line: Vec<_> = line.iter().map(wider).collect();
    let cover = select::polygon(&line, canvas, true);
    let mut kept = vec![0.0; mask.len()];
    let (w, row) = (canvas.w.max(0) as usize, cover.rect.w.max(1) as usize);
    for (y, from) in cover.data.chunks(row).enumerate() {
        let start = (cover.rect.y as usize + y) * w + cover.rect.x as usize;
        for (x, c) in from.iter().enumerate() {
            kept[start + x] = mask[start + x] * f32::from(*c) / 255.0;
        }
    }
    mask.copy_from_slice(&kept);
}

/// Selects the object that was marked.
fn cut_out(app: &mut PhotogonApp, ctx: &Context, op: SelectOp, m: Marked) {
    let kit = app.model(Model::Object);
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
                cut_out_box(&image, (x, y, right - x, bottom - y))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_leaves_out_what_is_outside_of_it() {
        let canvas = IRect::new(0, 0, 100, 60);
        let mut mask = vec![1.0; 6000];
        let line = [(20.0, 10.0), (60.0, 10.0), (60.0, 50.0), (20.0, 50.0)];
        inside(&mut mask, &line, canvas);
        let at = |x: usize, y: usize| mask[y * 100 + x];
        assert_eq!(
            (at(40, 30), at(60, 30), at(70, 30), at(5, 30)),
            (1.0, 1.0, 0.0, 0.0)
        );
        assert_eq!(bounds(&line, canvas), IRect::new(20, 10, 40, 40));
        assert!(bounds(&[], canvas).is_empty());
    }
}
