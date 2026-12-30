//! Quick Selection and Selection Brush. They go by color and edges.

use egui::Context;
use photogon_core::IRect;
use photogon_core::segment::{Image, Refine, RegionSettings, grow_region_scaled, refine};
use photogon_core::select::{Coverage, SelectOp};

use super::selecting::commit_coverage;
use super::{Phase, Pointer, Tool};
use crate::app::PhotogonApp;

/// Enhance Edge: a narrow fit to the picture and a little smoothing.
const ENHANCE: Refine = Refine {
    radius: 4.0,
    smooth: 2.0,
    feather: 0.0,
    contrast: 0.15,
    shift: 0.0,
};

/// A Quick Selection or Selection Brush stroke being drawn.
pub struct Stroke {
    op: SelectOp,
    points: Vec<(f32, f32)>,
}

/// A soft mask (0 to 1) over the whole canvas as selection coverage.
pub fn unit_coverage(rect: IRect, mask: &[f32]) -> Coverage {
    Coverage {
        rect,
        data: mask
            .iter()
            .map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)
            .collect(),
    }
}

/// What the options bar says, with Shift to add and Alt to take away. After
/// a stroke that starts a new selection the next ones add to it.
fn brush_operation(app: &mut PhotogonApp, p: Pointer) -> SelectOp {
    let chosen = &mut app.tools.options.pick.quick_op;
    let op = match (p.alt, p.shift) {
        (true, _) => SelectOp::Subtract,
        (_, true) => SelectOp::Add,
        _ => *chosen,
    };
    if *chosen == SelectOp::Replace && op != SelectOp::Subtract {
        *chosen = SelectOp::Add;
    }
    op
}

pub fn brush(app: &mut PhotogonApp, ctx: &Context, p: Pointer) {
    match p.phase {
        Phase::Press => {
            let op = brush_operation(app, p);
            app.tools.quick = Some(Stroke {
                op,
                points: vec![(p.x, p.y)],
            });
        }
        Phase::Drag => {
            if let Some(stroke) = &mut app.tools.quick {
                stroke.points.push((p.x, p.y));
            }
        }
        Phase::Release => finish_brush(app, ctx, p),
    }
    app.tools.points = app
        .tools
        .quick
        .as_ref()
        .map(|s| s.points.clone())
        .unwrap_or_default();
}

fn finish_brush(app: &mut PhotogonApp, ctx: &Context, p: Pointer) {
    let Some(mut stroke) = app.tools.quick.take() else {
        return;
    };
    stroke.points.push((p.x, p.y));
    let o = app.tools.options.pick;
    let settings = RegionSettings {
        radius: o.quick_size / 2.0,
        tolerance: o.quick_tolerance as f32 / 100.0,
        edge: o.quick_edge as f32 / 100.0,
        brush_only: app.tools.current == Tool::SelectionBrush,
    };
    let (op, points) = (stroke.op, stroke.points);
    commit_coverage(app, ctx, "Quick selection", op, move |doc| {
        let canvas = doc.canvas();
        let image = if o.quick_all_layers {
            Image::from_doc(doc, canvas)
        } else {
            Image::from_active(doc, canvas)
        };
        let mut mask = grow_region_scaled(&image, &points, settings);
        if o.quick_enhance && mask.iter().any(|&v| v != 0) {
            mask = refine(&image, &mask, ENHANCE);
        }
        Coverage {
            rect: canvas,
            data: mask,
        }
    });
}
