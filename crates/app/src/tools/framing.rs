//! The Frame tool (K): draws rectangle and ellipse frames, and takes hold of
//! a frame by its border and of the picture in it by itself. The Move tool
//! does the latter too.

use egui::{Pos2, Rect, pos2};
use kurbo::Affine;
use photogon_core::doc::{FramePart, PicFrame};
use photogon_core::transform::Deform;
use photogon_core::{IRect, LayerId, LayerKind};

use super::box_drag::{BoxDrag, hold_at};
use super::frame_hits::{NEAR, as_rect, frame_at};
use super::{Phase, Pointer};
use crate::app::PhotogonApp;
use crate::session::Tab;

/// What a drag of the Frame tool is doing.
#[derive(Clone, Debug, Default)]
pub enum Framing {
    #[default]
    Nothing,
    /// A new frame, from one corner to the other.
    Draw { from: Pos2, now: Rect },
    /// A part of a frame moves; this far so far.
    Carry {
        id: LayerId,
        part: FramePart,
        moved: (i32, i32),
    },
    /// The outline of a frame changes its size.
    Resize {
        id: LayerId,
        hold: BoxDrag,
        now: Rect,
    },
}

fn locked(tab: &Tab, id: LayerId) -> bool {
    tab.doc.layer(id).is_none_or(|l| l.locks().position)
}

/// Picks a part of a frame and starts carrying it.
fn take(app: &mut PhotogonApp, (id, border): (LayerId, bool), double: bool) -> bool {
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return false;
    };
    let empty = tab.doc.is_empty_frame(id);
    let part = match (double, border || empty) {
        (true, _) => FramePart::Both,
        (_, true) => FramePart::Frame,
        _ => FramePart::Content,
    };
    tab.doc.active = Some(id);
    tab.chosen = vec![id];
    tab.pick_part(id, part);
    (tab.mask_of, tab.vector_of) = (None, None);
    if locked(tab, id) {
        app.notice("The layer is locked. Unlock its position to move it.");
        return true;
    }
    tab.finish_gesture();
    tab.begin_gesture(match part {
        FramePart::Both => "Move",
        FramePart::Frame => "Move Frame",
        FramePart::Content => "Move Contents",
    });
    let moved = (0, 0);
    app.tools.framing = Framing::Carry { id, part, moved };
    true
}

/// A press of the Move tool on a frame. True when it takes hold of a part.
pub fn grab(app: &mut PhotogonApp, p: Pointer, auto: bool) -> bool {
    let Some(tab) = app.tab() else {
        return false;
    };
    let near = NEAR / tab.view.scale();
    let Some((id, border)) = frame_at(&tab.doc, pos2(p.x, p.y), near) else {
        return false;
    };
    let mine = tab.targets() == [id];
    // With both parts picked the layer moves as any other does.
    let whole = mine && tab.frame_part(id) == FramePart::Both && !p.double;
    if whole || !mine && !auto || p.alt || p.shift {
        return false;
    }
    take(app, (id, border), p.double)
}

pub fn pointer(app: &mut PhotogonApp, p: Pointer) {
    let at = pos2(p.x, p.y);
    if p.phase == Phase::Press {
        press(app, p, at);
        return;
    }
    follow(app, p);
}

fn press(app: &mut PhotogonApp, p: Pointer, at: Pos2) {
    let Some(tab) = app.tab() else {
        return;
    };
    let scale = tab.view.scale();
    let active = tab.doc.active_layer().filter(|l| l.frame().is_some());
    if let Some((id, r)) = active.map(|l| (l.id, as_rect(l.own_box())))
        && let Some(hold) = hold_at(r, at, 9.0 / scale)
        && !locked(tab, id)
    {
        let tab = &mut app.tabs[app.current];
        tab.finish_gesture();
        tab.begin_gesture("Resize Frame");
        tab.pick_part(id, FramePart::Frame);
        app.tools.framing = Framing::Resize { id, hold, now: r };
        return;
    }
    if let Some(hit) = frame_at(&tab.doc, at, NEAR / scale) {
        take(app, hit, p.double);
        return;
    }
    app.tools.framing = Framing::Draw {
        from: at,
        now: Rect::from_min_max(at, at),
    };
}

/// The rest of a drag that [`grab`] or a press began. True if there is one.
pub fn follow(app: &mut PhotogonApp, p: Pointer) -> bool {
    let at = pos2(p.x, p.y);
    let last = p.phase == Phase::Release;
    let anchor = app.tools.anchor;
    match app.tools.framing.clone() {
        Framing::Nothing => return false,
        Framing::Draw { from, .. } => {
            let now = super::box_drag::drawn(from, at, p.shift, p.alt);
            app.tools.framing = Framing::Draw { from, now };
            if last {
                draw_done(app, now);
            }
        }
        Framing::Carry { id, part, moved } => {
            let mut by = (
                (p.x - anchor.0).round() as i32,
                (p.y - anchor.1).round() as i32,
            );
            if p.shift && by.0.abs() > by.1.abs() {
                by.1 = 0;
            } else if p.shift {
                by.0 = 0;
            }
            let step = (by.0 - moved.0, by.1 - moved.1);
            if step != (0, 0)
                && let Some(tab) = app.tabs.get_mut(app.current)
            {
                if part == FramePart::Both {
                    tab.doc.translate_layer(id, step.0, step.1);
                } else {
                    tab.doc.move_frame_part(id, part, step.0, step.1);
                }
            }
            let moved = by;
            app.tools.framing = Framing::Carry { id, part, moved };
        }
        Framing::Resize { id, hold, now } => {
            let next = hold.to(at, p.shift, p.alt);
            if next != now
                && let Some(tab) = app.tabs.get_mut(app.current)
            {
                tab.doc.map_frame(id, &Deform::Affine(between(now, next)));
            }
            let now = next;
            app.tools.framing = Framing::Resize { id, hold, now };
        }
    }
    if last {
        let done = std::mem::take(&mut app.tools.framing);
        if let Framing::Carry { id, .. } | Framing::Resize { id, .. } = done
            && let Some(tab) = app.tabs.get_mut(app.current)
        {
            tab.doc.settle_frame(id);
            tab.finish_gesture();
        }
    }
    true
}

/// From one upright box to another.
pub fn between(a: Rect, b: Rect) -> Affine {
    let one = |v: f32| f64::from(v);
    let (w, h) = (a.width().max(1e-3), a.height().max(1e-3));
    Affine::translate((one(b.left()), one(b.top())))
        * Affine::scale_non_uniform(one(b.width() / w), one(b.height() / h))
        * Affine::translate((-one(a.left()), -one(a.top())))
}

/// The layer that a new frame at `r` goes round: the active one, if it is a
/// picture there.
fn picture_under(tab: &Tab, r: IRect) -> Option<LayerId> {
    let layer = tab.doc.active_layer()?;
    let fits = match layer.props.kind {
        LayerKind::Raster => !tab.doc.is_background(layer.id),
        LayerKind::Smart(_) => layer.frame().is_none(),
        _ => false,
    };
    let there = !layer.pixel_bounds().intersect(r).is_empty() && tab.doc.is_shown(layer.id);
    (fits && there && tab.targets().len() == 1).then_some(layer.id)
}

fn draw_done(app: &mut PhotogonApp, r: Rect) {
    let area = IRect::new(
        r.left().round() as i32,
        r.top().round() as i32,
        r.width().round() as i32,
        r.height().round() as i32,
    );
    if area.w < 2 || area.h < 2 {
        return;
    }
    let round = app.tools.options.frame_round;
    let Some(tab) = app.tab_mut() else {
        return;
    };
    let frame = if round {
        PicFrame::ellipse(area)
    } else {
        PicFrame::rect(area)
    };
    let under = picture_under(tab, area);
    let id = tab.edit("New Frame", |doc| {
        if let Some(id) = under
            && doc.frame_layer(id, frame.clone())
        {
            let made = doc.active.unwrap_or(id);
            if let Some(l) = doc.layer_mut(made) {
                l.props.name = format!("{} Frame", l.props.name);
            }
            return made;
        }
        let name = doc.unique_name("Frame");
        let id = doc.new_frame_layer(frame, &name);
        let middle = (area.x + area.w / 2, area.y + area.h / 2);
        doc.stand_on_board(id, (middle.0 as f32, middle.1 as f32));
        id
    });
    tab.doc.active = Some(id);
    tab.chosen = vec![id];
    tab.pick_part(id, FramePart::Frame);
}
