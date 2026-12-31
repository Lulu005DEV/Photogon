//! What the pointer does to the mesh.

use egui::Ui;
use photogon_core::filter::liquify::Tool;

use super::{Kit, Work};
use crate::stage::easel::Shown;
use crate::tools::input::{Phase, Pointer};

/// The tool that Alt changes `tool` into.
fn other(tool: Tool) -> Tool {
    match tool {
        Tool::Pucker => Tool::Bloat,
        Tool::Bloat => Tool::Pucker,
        Tool::TwirlClockwise => Tool::TwirlCounterclockwise,
        Tool::TwirlCounterclockwise => Tool::TwirlClockwise,
        Tool::Freeze => Tool::Thaw,
        Tool::Thaw => Tool::Freeze,
        same => same,
    }
}

pub(super) fn pointer(w: &mut Work, ui: &Ui, p: &Pointer) {
    let Kit::Tool(tool) = w.kit else {
        return;
    };
    let mut brush = w.brush();
    if w.pen {
        brush.pressure *= p.pressure;
    }
    let to = (p.x, p.y);
    match p.phase {
        Phase::Press => {
            w.note();
            w.last = Some(to);
            // With Shift a straight line from where the last stroke ended.
            if let (true, Some(from)) = (p.shift, w.ended) {
                along(w, tool, from, to, brush, p.alt);
            }
        }
        Phase::Drag => {
            if let Some(from) = w.last {
                along(w, tool, from, to, brush, p.alt);
                w.last = Some(to);
            }
        }
        Phase::Release => {
            w.ended = w.last.take();
            if w.steps.past().last() == Some(&w.mesh) {
                w.steps.forget();
            }
        }
    }
    ui.ctx().request_repaint();
}

type Spot = (f32, f32);

/// The tools that follow the way of the pointer; the others along it too,
/// so that a quick stroke has no holes.
fn along(
    w: &mut Work,
    tool: Tool,
    from: Spot,
    to: Spot,
    mut brush: photogon_core::filter::liquify::Brush,
    alt: bool,
) {
    match tool {
        Tool::ForwardWarp => w.mesh.push(from, to, brush),
        Tool::PushLeft => {
            if alt {
                brush.pressure = -brush.pressure;
            }
            w.mesh.push_left(from, to, brush);
        }
        Tool::Freeze | Tool::Thaw => {
            let tool = if alt { other(tool) } else { tool };
            let (dx, dy) = (to.0 - from.0, to.1 - from.1);
            let n = (dx.hypot(dy) / (brush.radius * 0.3).max(1.0))
                .ceil()
                .max(1.0);
            for i in 1..=n as usize {
                let t = i as f32 / n;
                w.mesh
                    .stamp(tool, (from.0 + dx * t, from.1 + dy * t), brush);
            }
        }
        _ => {}
    }
}

/// The tools that act for as long as the button is down.
pub(super) fn standing(w: &mut Work, ui: &Ui, shown: &Shown) {
    let (Kit::Tool(tool), Some(at)) = (w.kit, w.last) else {
        return;
    };
    if matches!(tool, Tool::ForwardWarp | Tool::PushLeft) {
        return;
    }
    let (dt, alt) = ui.input(|i| (i.stable_dt, i.modifiers.alt));
    let tool = if alt { other(tool) } else { tool };
    // As often as on a screen with 60 pictures a second.
    let times = (dt * 60.0).round().clamp(1.0, 5.0) as usize;
    let brush = w.brush();
    for _ in 0..times {
        w.mesh.stamp(tool, at, brush);
    }
    shown.response.ctx.request_repaint();
}
