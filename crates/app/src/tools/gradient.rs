//! The Gradient tool. By default a drag makes a Gradient Fill layer (see
//! `gradient_fill`). With Classic Gradient chosen it paints into the layer:
//! the gradient waits with its ends and colour stops on the canvas, and
//! anything changed in the options bar or Gradients panel shows at once.
//! Enter, a click elsewhere, another tool or any command applies it as one
//! undo step.

use egui::Context;
use photogon_core::LayerId;
use photogon_core::paint::can_paint;

pub use super::gradient_apply::{cancel, commit, current, key, refresh, set_ramp};
use super::{Phase, Pointer, fill, gradient_fill};
use crate::app::PhotogonApp;
use crate::canvas::view::View;

type Spot = (f32, f32);

/// What a drag is moving.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Grab {
    Start,
    End,
    Stop(usize),
}

/// The line a gradient runs along.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub a: Spot,
    pub b: Spot,
}

/// A classic gradient waiting to be painted into its layer.
pub struct Session {
    pub layer: LayerId,
    pub line: Line,
    pub(super) grab: Option<Grab>,
    /// What the preview on screen was drawn from.
    pub(super) shown: String,
}

impl Line {
    pub fn length(&self) -> f32 {
        (self.b.0 - self.a.0).hypot(self.b.1 - self.a.1)
    }

    /// The point `pos` of the way along the line.
    pub fn at(&self, pos: f32) -> Spot {
        (
            self.a.0 + (self.b.0 - self.a.0) * pos,
            self.a.1 + (self.b.1 - self.a.1) * pos,
        )
    }

    /// True when `at` is on the line, give or take part of `reach`.
    pub(super) fn is_near(&self, at: Spot, reach: f32) -> bool {
        let t = self.along(at);
        if self.length() < 1.0 || !(0.0..=1.0).contains(&t) {
            return false;
        }
        let on = self.at(t);
        (on.0 - at.0).hypot(on.1 - at.1) <= reach * 0.6
    }

    /// How far along the line the point `p` is, 0 at the start, 1 at the end.
    pub(super) fn along(&self, p: Spot) -> f32 {
        let (dx, dy) = (self.b.0 - self.a.0, self.b.1 - self.a.1);
        let len2 = (dx * dx + dy * dy).max(1e-6);
        ((p.0 - self.a.0) * dx + (p.1 - self.a.1) * dy) / len2
    }
}

/// True when the Gradient tool should take the pointer itself.
pub fn wants(app: &PhotogonApp) -> bool {
    let on_fill = !app.tools.options.gradient_classic && app.tools.gradient_link.is_some();
    app.tools.current == super::Tool::Gradient
        && (on_fill || app.tab().is_some_and(|t| t.mask_target().is_none()))
        && (app.gradient.is_some() || !(app.jobs.is_busy() || app.preview.is_some()))
}

pub fn pointer(app: &mut PhotogonApp, ctx: &Context, view: View, p: Pointer) {
    if !app.tools.options.gradient_classic && app.gradient.is_none() {
        return gradient_fill::pointer(app, ctx, view, p);
    }
    match p.phase {
        Phase::Press => press(app, view, p),
        Phase::Drag => drag(app, p),
        Phase::Release => release(app),
    }
    refresh(app, ctx);
}

fn press(app: &mut PhotogonApp, view: View, p: Pointer) {
    if p.alt && app.gradient.is_none() {
        return fill::eyedropper(app, p);
    }
    let reach = 8.0 / view.scale();
    let at = (p.x, p.y);
    let line = app.gradient.as_ref().map(|s| s.line);
    if let Some(grab) = line.and_then(|l| hit(app, l, at, reach)) {
        if let Some(i) = stop_of(app, grab) {
            app.gradients.selected = i;
        }
        if let Some(s) = &mut app.gradient {
            s.grab = Some(grab);
        }
        return;
    }
    if let Some(line) = line.filter(|l| l.is_near(at, reach)) {
        let i = add_stop(app, line, at);
        if let Some(s) = &mut app.gradient {
            s.grab = Some(Grab::Stop(i));
        }
        return;
    }
    commit(app);
    if crate::commands::pixels_first::ask_tool(app, super::Tool::Gradient) {
        app.tools.pressed = false;
        return;
    }
    let Some(layer) = app.tab().and_then(|t| {
        let id = t.doc.active?;
        can_paint(&t.doc, id).then_some(id)
    }) else {
        app.cannot_paint("Gradient Tool");
        return;
    };
    app.gradient = Some(Session {
        layer,
        line: Line { a: at, b: at },
        grab: Some(Grab::End),
        shown: String::new(),
    });
}

/// A click on the line adds a stop there, and chooses it.
pub(super) fn add_stop(app: &mut PhotogonApp, line: Line, at: Spot) -> usize {
    let mut ramp = current(app).ramp;
    let i = ramp.insert(line.along(at).clamp(0.0, 1.0));
    set_ramp(app, ramp);
    app.gradients.selected = i;
    i
}

/// The stop that a handle stands for, if there is one there.
pub(super) fn stop_of(app: &PhotogonApp, grab: Grab) -> Option<usize> {
    let stops = &current(app).ramp.stops;
    match grab {
        Grab::Stop(i) => Some(i),
        Grab::Start => stops.iter().position(|s| s.pos <= 0.001),
        Grab::End => stops.iter().rposition(|s| s.pos >= 0.999),
    }
}

/// Moves stop `i` to where the pointer is along the line.
pub(super) fn move_stop(app: &mut PhotogonApp, line: Line, i: usize, at: Spot) {
    let mut ramp = current(app).ramp;
    ramp.move_stop(i, line.along(at).clamp(0.0, 1.0));
    set_ramp(app, ramp);
}

/// The handle at `at`, if there is one within `reach`.
pub(super) fn hit(app: &PhotogonApp, s: Line, at: Spot, reach: f32) -> Option<Grab> {
    let near = |q: Spot| (q.0 - at.0).hypot(q.1 - at.1) <= reach;
    // The first and last stops lie on the ends, and there the ends win.
    if near(s.b) {
        return Some(Grab::End);
    }
    if near(s.a) {
        return Some(Grab::Start);
    }
    let stops = &current(app).ramp.stops;
    // The selected stop wins over one it covers.
    let chosen = app.gradients.selected;
    let order = (0..stops.len())
        .filter(|&i| i != chosen)
        .chain(Some(chosen));
    let stop = order
        .rev()
        .find(|&i| stops.get(i).is_some_and(|st| near(s.at(st.pos))));
    stop.map(Grab::Stop)
}

fn drag(app: &mut PhotogonApp, p: Pointer) {
    let at = (p.x, p.y);
    let Some(s) = &mut app.gradient else {
        return;
    };
    let line = s.line;
    match s.grab {
        Some(Grab::End) => s.line.b = fill::constrain(line.a, at, p.shift),
        Some(Grab::Start) => s.line.a = at,
        Some(Grab::Stop(i)) => move_stop(app, line, i, at),
        None => {}
    }
}

fn release(app: &mut PhotogonApp) {
    let Some(s) = &mut app.gradient else {
        return;
    };
    s.grab = None;
    if s.line.length() < 1.0 {
        app.gradient = None;
        app.cancel_preview();
        app.status = "Drag to set the gradient's direction and length.".into();
    }
}
