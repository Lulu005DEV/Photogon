//! Dragging tabs and groups: what the pointer carries, the blue line where
//! it would land, and the drop.

use egui::{
    Color32, Context, FontId, Id, Key, LayerId, Order, Rect, Response, Stroke, StrokeKind, vec2,
};

use crate::app::PhotogonApp;
use crate::theme;
use crate::workspace::dragging::{self, Mark};
use crate::workspace::layout::Spot;
use crate::workspace::layout_ops::{Dragged, Target};

/// The colour of the drop line.
pub const BLUE: Color32 = Color32::from_rgb(0x3d, 0x9b, 0xff);

/// Follows a drag that starts on a tab or on a group's bar. A whole floating
/// group moves with the pointer; anything else waits for the drop.
pub fn track(app: &mut PhotogonApp, response: &Response, spot: Spot, what: Dragged) {
    if response.drag_started() {
        app.workspace.panel_drag = Some(what);
    }
    if app.workspace.panel_drag != Some(what) {
        return;
    }
    if response.dragged()
        && let (Dragged::Group(_), Spot::Float(i)) = (what, spot)
        && let Some(f) = app.settings.layout.floats.get_mut(i)
    {
        let by = response.drag_delta();
        f.pos = [f.pos[0] + by.x, f.pos[1] + by.y];
    }
    if response.drag_stopped() {
        app.workspace.dropped = response.ctx.input(|i| i.pointer.latest_pos());
    }
}

/// Called at the end of the frame, once every column has said where it is:
/// shows where the panel would go, or puts it there.
pub fn finish(app: &mut PhotogonApp, ctx: &Context) {
    let dropped = app.workspace.dropped.take();
    let Some(what) = app.workspace.panel_drag else {
        return;
    };
    let (held, cancel) = ctx.input(|i| (i.pointer.any_down(), i.key_pressed(Key::Escape)));
    if cancel || (!held && dropped.is_none()) {
        app.workspace.panel_drag = None;
        return;
    }
    let geo = &app.workspace.geometry;
    if let Some(at) = dropped {
        let target = dragging::target(geo, what, at);
        app.workspace.panel_drag = None;
        app.workspace.flyout = None;
        let floats = |app: &PhotogonApp| {
            let found = app.settings.layout.find(what.panel());
            matches!(found, Some((Spot::Float(_), _)))
        };
        let moved_already = matches!(what, Dragged::Group(_)) && floats(app);
        if !(moved_already && matches!(target, Target::Float(_))) {
            app.settings.layout.place(what, target);
        }
        ctx.request_repaint();
    } else if let Some(at) = ctx.pointer_latest_pos() {
        let target = dragging::target(geo, what, at);
        paint(app, ctx, what, at, dragging::mark(geo, target));
    }
}

fn paint(app: &PhotogonApp, ctx: &Context, what: Dragged, at: egui::Pos2, mark: Mark) {
    let layer = LayerId::new(Order::Tooltip, Id::NULL.with("panel-ghost"));
    let painter = ctx.layer_painter(layer);
    if let Some(rect) = mark.around {
        let wash = BLUE.gamma_multiply(0.18);
        painter.rect(rect, 2.0, wash, Stroke::new(1.5, BLUE), StrokeKind::Inside);
    }
    if let Some(line) = mark.line {
        painter.line_segment(line, Stroke::new(3.0, BLUE));
    }
    let id = what.panel();
    let more = match what {
        Dragged::Group(_) => {
            let layout = &app.settings.layout;
            let group = layout.find(id).and_then(|(spot, _)| layout.group(spot));
            group.map_or(0, |g| g.tabs.len().saturating_sub(1))
        }
        Dragged::Tab(_) => 0,
    };
    let text = if more > 0 {
        format!("{} +{more}", id.tab())
    } else {
        id.tab().to_owned()
    };
    let galley = painter.layout_no_wrap(text, FontId::proportional(13.0), theme::text());
    let around = Rect::from_min_size(at + vec2(14.0, 10.0), galley.size() + vec2(14.0, 8.0));
    painter.rect(
        around,
        3.0,
        theme::raised(),
        Stroke::new(1.0, theme::border()),
        StrokeKind::Inside,
    );
    painter.galley(around.min + vec2(7.0, 4.0), galley, theme::text());
}
