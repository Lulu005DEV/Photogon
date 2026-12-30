//! The tools of Select and Mask on the picture.

use egui::Context;
use photogon_ai::Model;
use photogon_core::IRect;
use photogon_core::segment::{Image, RegionSettings, cut_out_box, grow_region_scaled};
use photogon_core::select::{self, SelectOp};

use super::tip::{Tip, paint};
use super::{Brushing, Session};
use crate::app::PhotogonApp;
use crate::models::find as models;
use crate::tools::quick::unit_coverage;
use crate::tools::{Phase, Pointer};

/// A stroke, a lasso or a box being drawn, in document pixels.
#[derive(Clone, Debug, Default)]
pub struct Stroke {
    pub points: Vec<(f32, f32)>,
    /// It takes away.
    pub taking: bool,
}

pub(super) fn pointer(app: &mut PhotogonApp, ctx: &Context, p: Pointer) {
    let Some(s) = app.refining.as_mut() else {
        return;
    };
    match p.phase {
        Phase::Press => {
            s.pressed = true;
            s.stroke = Some(Stroke {
                points: vec![(p.x, p.y)],
                taking: s.taking != p.alt,
            });
        }
        Phase::Drag | Phase::Release => {
            if let Some(stroke) = &mut s.stroke {
                stroke.points.push((p.x, p.y));
            }
        }
    }
    if p.phase != Phase::Release {
        return;
    }
    s.pressed = false;
    let Some(stroke) = s.stroke.take() else {
        return;
    };
    let w = s.w;
    let tip = Tip {
        radius: s.size / 2.0,
        hardness: s.hardness,
    };
    match s.tool {
        Brushing::Edge => s.edit_brushed(|mask| {
            let tip = Tip {
                hardness: 1.0,
                ..tip
            };
            paint(mask, w, &stroke.points, tip, stroke.taking);
        }),
        Brushing::Brush => s.edit_base(|mask| {
            paint(mask, w, &stroke.points, tip, stroke.taking);
        }),
        Brushing::Lasso if stroke.points.len() > 2 => {
            let canvas = s.doc.canvas();
            let shape = select::polygon(&stroke.points, canvas, true);
            let whole: Vec<u8> = (0..canvas.h)
                .flat_map(|y| (0..canvas.w).map(move |x| (x, y)))
                .map(|(x, y)| shape.at(x, y))
                .collect();
            s.combine(operation(stroke.taking), &whole);
        }
        Brushing::Quick => quick(app, ctx, stroke),
        Brushing::Object => object(app, ctx, stroke),
        _ => {}
    }
}

fn operation(taking: bool) -> SelectOp {
    if taking {
        SelectOp::Subtract
    } else {
        SelectOp::Add
    }
}

/// Finds a shape away from the window's own thread, then joins it.
fn find(
    app: &mut PhotogonApp,
    ctx: &Context,
    op: SelectOp,
    work: impl FnOnce(&Image) -> Option<Vec<u8>> + Send + 'static,
) {
    let Some(s) = app.refining.as_ref() else {
        return;
    };
    let (tab, image) = (s.tab, s.image.clone());
    let everything = s.all_layers.then(|| s.doc.clone());
    app.jobs.spawn_held(ctx, "Select and Mask", move || {
        let shape = match everything {
            Some(doc) => work(&Image::from_doc(&doc, doc.canvas())),
            None => work(&image),
        };
        Box::new(move |app: &mut PhotogonApp| {
            let session = app.refining.as_mut().filter(|s| s.tab == tab);
            match (session, shape) {
                (Some(s), Some(shape)) if shape.iter().any(|&v| v != 0) => s.combine(op, &shape),
                _ => app.status = "Select and Mask: nothing was found there.".into(),
            }
        })
    });
}

fn quick(app: &mut PhotogonApp, ctx: &Context, stroke: Stroke) {
    let o = app.tools.options.pick;
    let Some(s) = &app.refining else {
        return;
    };
    let settings = RegionSettings {
        radius: s.size / 2.0,
        tolerance: o.quick_tolerance as f32 / 100.0,
        edge: o.quick_edge as f32 / 100.0,
        brush_only: false,
    };
    find(app, ctx, operation(stroke.taking), move |image| {
        Some(grow_region_scaled(image, &stroke.points, settings))
    });
}

fn object(app: &mut PhotogonApp, ctx: &Context, stroke: Stroke) {
    let (Some(&a), Some(&b), Some(s)) =
        (stroke.points.first(), stroke.points.last(), &app.refining)
    else {
        return;
    };
    let canvas = s.doc.canvas();
    let area = IRect::from_corners(
        a.0.round() as i32,
        a.1.round() as i32,
        b.0.round() as i32,
        b.1.round() as i32,
    )
    .intersect(canvas);
    if area.w < 4 || area.h < 4 {
        app.status = "Drag a box around the object.".into();
        return;
    }
    let spot = (
        area.x as usize,
        area.y as usize,
        area.w as usize,
        area.h as usize,
    );
    let ends = [area.x, area.y, area.right(), area.bottom()].map(|v| v as f32);
    let kit = app.model(Model::Object);
    find(app, ctx, operation(stroke.taking), move |image| {
        let by_model = kit.map(|kit| models::in_box(&kit, image, ends, None));
        let mask = match by_model {
            Some(Ok(mask)) => Some(mask),
            _ => cut_out_box(image, spot),
        };
        mask.map(|m| unit_coverage(canvas, &m).data)
    });
}

/// Select Subject in place of what is selected.
pub(super) fn subject(app: &mut PhotogonApp, ctx: &Context) {
    if app.offer_model(Model::Subject, None) {
        return;
    }
    let kit = app.model(Model::Subject);
    find(app, ctx, SelectOp::Replace, move |image| {
        let canvas = IRect::new(0, 0, image.w as i32, image.h as i32);
        let mask = match kit.map(|kit| models::subject(&kit, image)) {
            Some(Ok(mask)) => mask,
            _ => photogon_core::segment::find_subject(image),
        };
        mask.map(|m| unit_coverage(canvas, &m).data)
    });
}

/// Refine Hair: the edge of what is selected, as the model sees it.
pub(super) fn hair(app: &mut PhotogonApp, ctx: &Context) {
    if app.offer_model(Model::Subject, None) {
        return;
    }
    let Some(kit) = app.model(Model::Subject) else {
        app.status = "Refine Hair needs the model BiRefNet lite: see Preferences, Image \
                      Processing. The Refine Edge Brush works without it."
            .into();
        return;
    };
    let Some(base) = app.refining.as_ref().map(|s| s.now.base.clone()) else {
        return;
    };
    find(app, ctx, SelectOp::Replace, move |image| {
        models::hair(&kit, image, &base).ok().flatten()
    });
}

impl Session {
    pub fn clear(&mut self) {
        self.edit_base(|base| base.fill(0));
        std::sync::Arc::make_mut(&mut self.now.brushed).fill(0);
    }

    pub fn invert(&mut self) {
        self.edit_base(|base| base.iter_mut().for_each(|v| *v = 255 - *v));
    }
}
