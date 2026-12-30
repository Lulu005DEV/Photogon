//! Carrying layers, or selected pixels, from one open document to another:
//! drag them onto its tab, wait for it to come to the front, and drop them
//! on the picture.

use std::sync::Arc;

use egui::{Align2, Color32, Context, DragAndDrop, FontId, Pos2, Ui, vec2};
use photogon_core::transform::transform_bounds_whole;
use photogon_core::{Document, IRect, LayerId};

use crate::app::PhotogonApp;
use crate::canvas::view::View;
use crate::panels::layers::LayerDrag;
use crate::theme;
use crate::tools::{Tool, moving};

/// How long, in seconds, a tab must be held over before it comes forward.
const WAIT: f64 = 0.35;

/// Where carried layers land.
#[derive(Clone, Copy, Debug, Default)]
pub struct Landing {
    /// Where they were dropped on the picture; the middle without it.
    pub at: Option<(f32, f32)>,
    /// They keep the place they had on their own picture.
    pub same: bool,
    /// Their place in the list: a group, and how many layers go below.
    pub place: Option<(Option<LayerId>, usize)>,
}

fn middle(r: IRect) -> (f32, f32) {
    (r.x as f32 + r.w as f32 / 2.0, r.y as f32 + r.h as f32 / 2.0)
}

/// How far `made` has to move to land.
fn shift(doc: &Document, made: &[LayerId], drag: &LayerDrag, to: Landing) -> (i32, i32) {
    if to.same {
        return (0, 0);
    }
    let area = made
        .iter()
        .filter_map(|&id| transform_bounds_whole(doc, id))
        .reduce(|a, b| a.union(b))
        .unwrap_or(doc.canvas());
    let held = drag.grab.filter(|_| to.at.is_some());
    let held = held.unwrap_or_else(|| middle(area));
    let spot = to.at.unwrap_or_else(|| middle(doc.canvas()));
    (
        (spot.0 - held.0).round() as i32,
        (spot.1 - held.1).round() as i32,
    )
}

/// Copies what is carried into the front document, as one step.
pub fn bring(app: &mut PhotogonApp, drag: &LayerDrag, to: Landing) {
    let clip = match &drag.pixels {
        Some(clip) => Some(clip.as_ref().clone()),
        None => app
            .tabs
            .iter()
            .find(|t| t.id == drag.from)
            .and_then(|t| t.doc.copy_layers(&drag.ids)),
    };
    let (Some(clip), Some(tab)) = (clip, app.tabs.get_mut(app.current)) else {
        return;
    };
    let made = tab.edit("Drag Layers in", |doc| {
        let made = doc.paste_layers(&clip);
        let (dx, dy) = shift(doc, &made, drag, to);
        for &id in &made {
            doc.shift_layer(id, dx, dy);
        }
        if let Some((parent, index)) = to.place {
            doc.move_layers(&made, parent, index);
        }
        made
    });
    tab.doc.active = made.last().copied().or(tab.doc.active);
    tab.chosen = made;
}

/// The tab, other than the one in front, that the pointer is over.
fn other_tab(app: &PhotogonApp, at: Pos2) -> Option<u64> {
    let front = app.tab()?.id;
    let mut tabs = app.workspace.geometry.tabs.iter();
    tabs.find(|(id, rect)| *id != front && rect.contains(at))
        .map(|(id, _)| *id)
}

/// Picks up what the Move tool is dragging when the pointer reaches the tab
/// of another document. The picture it leaves goes back to how it was.
pub fn lift(app: &mut PhotogonApp, ctx: &Context) {
    let moving = app.tools.current == Tool::Move || app.tools.temp_move;
    if !app.tools.pressed || !moving || app.transform.is_some() {
        return;
    }
    let at = ctx.input(|i| i.pointer.latest_pos());
    if at.and_then(|at| other_tab(app, at)).is_none() {
        return;
    }
    let mode = app.tools.move_mode;
    let grab = Some(app.tools.anchor);
    app.tools.pressed = false;
    app.tools.temp_move = false;
    app.tools.moved = (0, 0);
    app.workspace.snap.clear();
    app.workspace.snap.moving = None;
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    tab.floats.dragging = None;
    tab.cancel_gesture();
    let pixels = match mode {
        moving::Mode::Layers => None,
        moving::Mode::Pixels { id, .. } => {
            let mut scratch = tab.doc.clone();
            let made = scratch.layer_via_selection(id, false);
            made.and_then(|id| scratch.copy_layers(&[id])).map(Arc::new)
        }
    };
    let drag = LayerDrag {
        from: tab.id,
        ids: tab.linked_targets(),
        grab,
        pixels,
    };
    if mode == moving::Mode::Layers || drag.pixels.is_some() {
        DragAndDrop::set_payload(ctx, drag);
    }
}

/// Brings a tab forward once layers have been held over it for a moment,
/// and copies them in at once if they are let go on the tab itself.
pub fn over_tabs(app: &mut PhotogonApp, ctx: &Context) {
    let carried = DragAndDrop::payload::<LayerDrag>(ctx);
    let at = ctx.input(|i| i.pointer.latest_pos());
    let over = carried
        .as_ref()
        .and(at)
        .and_then(|at| other_tab(app, at))
        .filter(|_| app.preview.is_none());
    let (Some(drag), Some(id)) = (carried, over) else {
        app.workspace.waiting_tab = None;
        return;
    };
    let (now, released, shift) =
        ctx.input(|i| (i.time, i.pointer.any_released(), i.modifiers.shift));
    let since = match app.workspace.waiting_tab {
        Some((waiting, since)) if waiting == id => since,
        _ => now,
    };
    app.workspace.waiting_tab = Some((id, since));
    if !released && now - since < WAIT {
        ctx.request_repaint();
        return;
    }
    app.workspace.waiting_tab = None;
    if let Some(index) = app.tabs.iter().position(|t| t.id == id) {
        app.switch_to(index);
    }
    if released {
        DragAndDrop::clear_payload(ctx);
        let to = Landing {
            same: shift,
            ..Landing::default()
        };
        bring(app, &drag, to);
    }
}

/// Drops what is carried on the picture. True while something is, so that
/// the tools leave the pointer alone.
pub fn over_canvas(app: &mut PhotogonApp, ui: &Ui, view: View) -> bool {
    let ctx = ui.ctx();
    let Some(drag) = DragAndDrop::payload::<LayerDrag>(ctx) else {
        return DragAndDrop::has_any_payload(ctx);
    };
    let Some(at) = ctx.input(|i| i.pointer.latest_pos()) else {
        return true;
    };
    let foreign = app.tab().is_some_and(|t| t.id != drag.from);
    let here = view.area.contains(at) && ctx.layer_id_at(at) == Some(ui.layer_id());
    if !here || app.preview.is_some() {
        return true;
    }
    if !foreign {
        if app.tabs.len() > 1 {
            hint(ctx, at, "Hold over another document's tab, then drop");
        }
        return true;
    }
    hint(ctx, at, "Release to copy it here. Shift keeps its place");
    let (released, shift) = ctx.input(|i| (i.pointer.any_released(), i.modifiers.shift));
    if released {
        DragAndDrop::clear_payload(ctx);
        let p = view.to_doc(at);
        let to = Landing {
            at: Some((p.x, p.y)),
            same: shift,
            place: None,
        };
        bring(app, &drag, to);
    }
    true
}

fn hint(ctx: &Context, at: Pos2, text: &str) {
    let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::NULL.with("carry-over"));
    let painter = ctx.layer_painter(layer);
    let galley = painter.layout_no_wrap(text.into(), FontId::proportional(12.0), theme::accent());
    let area = Align2::LEFT_TOP.anchor_size(at + vec2(16.0, 14.0), galley.size());
    painter.rect_filled(
        area.expand2(vec2(6.0, 3.0)),
        3.0,
        Color32::from_black_alpha(190),
    );
    painter.galley(area.min, galley, theme::accent());
}
