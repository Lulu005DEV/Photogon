//! "Show Transform Controls": the box and its handles are there before a
//! transform begins, and grabbing one begins it. With the Move tool they are
//! around what it would move, with a selection tool around the selection.

use egui::{Context, Painter, Pos2, Rect, Vec2, pos2};
use photogon_core::select;
use photogon_core::transform::transform_bounds;

use super::Mode;
use super::drag::{Grip, HANDLES};
use crate::app::PhotogonApp;
use crate::canvas::view::View;
use crate::commands::Command;
use crate::tools::overlay::{handle, line};
use crate::tools::{Phase, Pointer, Tool};

/// How close to a handle the pointer takes hold of it, in points, and how
/// far outside the box it still turns it.
const REACH: f32 = 9.0;
const TURNING: f32 = 24.0;
/// Shorter sides, in points, have no handle in the middle.
const SHORT: f32 = 36.0;

/// What there is to take hold of.
#[derive(Clone, Copy, Debug)]
pub struct Around {
    /// Only the outline of the selection, without the picture in it.
    outline: bool,
    /// The box is that of the selection.
    selection: bool,
    r: Rect,
}

/// The tools whose shape is a selection. Those that paint one are left out,
/// since a handle would be in the way of the brush, and those for one line of
/// pixels, since a line has no sides.
fn selects(tool: Tool) -> bool {
    use Tool as T;
    matches!(
        tool,
        T::RectSelect
            | T::EllipseSelect
            | T::Lasso
            | T::PolyLasso
            | T::MagneticLasso
            | T::ObjectSelect
            | T::Wand
    )
}

/// The box around the layers the Move tool would move, or around what of
/// them is selected.
fn layers(app: &PhotogonApp) -> Option<Rect> {
    let tab = app.tab()?;
    let targets = tab.linked_targets();
    let framed = tab.part_to_change(&targets);
    let area = targets
        .into_iter()
        .filter(|&id| tab.doc.can_transform(id))
        .filter_map(|id| match framed {
            Some((id, part)) => tab.doc.part_box(id, part),
            None => transform_bounds(&tab.doc, id),
        })
        .reduce(|a, b| a.union(b))?;
    Some(rect(area))
}

fn rect(area: photogon_core::IRect) -> Rect {
    Rect::from_min_max(
        pos2(area.x as f32, area.y as f32),
        pos2(area.right() as f32, area.bottom() as f32),
    )
}

/// What the handles are around now, if there are any.
fn around(app: &PhotogonApp) -> Option<Around> {
    let tools = &app.tools;
    let busy = app.transform.is_some()
        || app.preview.is_some()
        || app.gradient.is_some()
        || app.jobs.is_busy()
        || tools.magnetic.is_some()
        || !tools.points.is_empty();
    let shown = tools.options.transform.controls && !busy;
    let tab = app.tab().filter(|_| shown)?;
    let moves = tools.current == Tool::Move;
    if !(moves || selects(tools.current)) {
        return None;
    }
    let hidden = tab.proof.aids.quick_mask || !app.settings.guides.shows(|s| s.selection_edges);
    let Some(selected) = select::bounds(&tab.doc).filter(|_| !hidden) else {
        let r = moves.then(|| layers(app)).flatten()?;
        let (outline, selection) = (false, false);
        return Some(Around {
            outline,
            selection,
            r,
        });
    };
    // A selection tool may have been told to take the picture along, too.
    // Text, shapes and the like cannot be changed in part.
    let along = moves || tools.options.transform.with_picture;
    let picture = along && super::finish::only_pixels(app) && layers(app).is_some();
    Some(Around {
        outline: !picture,
        selection: true,
        r: rect(selected),
    })
}

fn spot(r: Rect, (x, y): (f32, f32)) -> Pos2 {
    pos2(
        r.center().x + r.width() / 2.0 * x,
        r.center().y + r.height() / 2.0 * y,
    )
}

/// The handles a box of this size on the screen has room for.
fn handles(r: Rect, view: View) -> impl Iterator<Item = (f32, f32)> {
    let size = r.size() * view.scale();
    HANDLES.into_iter().filter(move |h| {
        let middle = Vec2::new(h.0, h.1) * size;
        let roomy = size.x >= SHORT && middle.y != 0.0 || size.y >= SHORT && middle.x != 0.0;
        h.0 != 0.0 && h.1 != 0.0 || roomy
    })
}

/// What pressing at `at` would do to the box: scale it by a handle, turn it
/// from just outside, or nothing.
fn grip(r: Rect, view: View, at: Pos2) -> Option<Grip> {
    let pointer = view.to_screen(at);
    let inside = r.contains(at);
    // A small box keeps a middle to press in.
    let side = r.size().min_elem() * view.scale();
    let reach = if inside {
        REACH.min(side / 4.0).max(2.0)
    } else {
        REACH
    };
    let near = handles(r, view)
        .map(|h| (h, view.to_screen(spot(r, h)).distance(pointer)))
        .filter(|h| h.1 <= reach)
        .min_by(|a, b| a.1.total_cmp(&b.1));
    if let Some(((x, y), _)) = near {
        return Some(Grip::Scale(x, y));
    }
    let away = view.to_screen(r.clamp(at)).distance(pointer);
    (!inside && away <= TURNING).then_some(Grip::Rotate)
}

/// What the pointer would take hold of, the middle of the box, and the
/// directions of its sides, for the cursor.
pub(super) fn under(app: &PhotogonApp, view: View, at: Pos2) -> Option<(Grip, Rect)> {
    let found = around(app).filter(|_| !app.tools.pressed)?;
    Some((grip(found.r, view, at)?, found.r))
}

/// Begins a transform when a handle is pressed. True when it did.
pub fn grab(app: &mut PhotogonApp, ctx: &Context, view: View, p: Pointer) -> bool {
    if p.phase != Phase::Press || p.ctrl || p.alt {
        return false;
    }
    let Some(found) = around(app) else {
        return false;
    };
    let selecting = app.tools.current != Tool::Move;
    let Some(grip) = grip(found.r, view, pos2(p.x, p.y)) else {
        return false;
    };
    let command = if found.outline {
        Command::TransformSelectionHandles
    } else {
        Command::FreeTransform
    };
    // With a selection tool Shift adds to the selection.
    if selecting && p.shift || !command.enabled(app) {
        return false;
    }
    super::begin::begin_around(app, Mode::Free, found.outline, found.selection);
    let Some(session) = &mut app.transform else {
        return false;
    };
    // A click beside the box is for a selection tool, and for one that works
    // with clicks a click on a handle, too.
    let clicks = matches!(app.tools.current, Tool::Wand | Tool::ObjectSelect);
    let theirs = selecting && (clicks || grip == Grip::Rotate);
    session.grabbed = Some(super::Grabbed(theirs.then_some(p)));
    super::pointer(app, ctx, view, p);
    true
}

pub fn draw(app: &PhotogonApp, painter: &Painter, view: View) {
    // Out of the way while the layer is being dragged.
    let Some(Around { selection, r, .. }) = around(app).filter(|_| !app.tools.pressed) else {
        return;
    };
    let corners = [
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
    ]
    .map(|p| view.to_screen(p));
    // The outline of a selection is there already.
    if !selection {
        for i in 0..4 {
            line(painter, corners[i], corners[(i + 1) % 4]);
        }
    }
    for h in handles(r, view) {
        handle(painter, view.to_screen(spot(r, h)));
    }
}
