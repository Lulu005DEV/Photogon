//! The Gradient tool's usual way of working: a drag makes a Gradient Fill
//! layer, and while such a layer is active its line and stops are on the
//! canvas. The options bar and the Gradients panel show that layer's
//! gradient, and what is changed there goes to the layer.

use egui::{Context, Id};
use photogon_core::doc::{MaskStart, add_mask};
use photogon_core::fill::{Fill, GradientFill};
use photogon_core::{Layer, LayerKind};

use super::gradient::{Grab, Line, add_stop, current, hit, move_stop, set_ramp, stop_of};
use super::gradient_link::{Link, lay, line, sync, wanted};
use super::{Phase, Pointer, fill};
use crate::app::PhotogonApp;
use crate::canvas::view::View;
use crate::color_picker;

pub(super) fn stop_box() -> Id {
    Id::unique("gradient-stop-on-canvas")
}

pub fn pointer(app: &mut PhotogonApp, ctx: &Context, view: View, p: Pointer) {
    let at = (p.x, p.y);
    match p.phase {
        Phase::Press if p.alt => fill::eyedropper(app, p),
        Phase::Press => press(app, view, p),
        Phase::Drag => drag(app, ctx, at, p.shift),
        Phase::Release => {
            app.tools.sampled_from = None;
            if app.tools.gradient_start.take().is_some() {
                app.status = "Drag to set the gradient's direction and length.".into();
            }
            let grab = app.tools.gradient_link.as_mut().and_then(|l| l.grab.take());
            if let Some(grab) = grab.filter(|_| p.double) {
                pick_color(app, ctx, grab);
            }
        }
    }
}

/// A double-click on a stop asks for its color.
fn pick_color(app: &PhotogonApp, ctx: &Context, grab: Grab) {
    let stop = stop_of(app, grab).and_then(|i| current(app).ramp.stops.get(i).copied());
    if let Some(stop) = stop {
        color_picker::open(ctx, stop_box(), "Stop Color", stop.color, true);
    }
}

fn press(app: &mut PhotogonApp, view: View, p: Pointer) {
    let at = (p.x, p.y);
    let reach = 8.0 / view.scale();
    let line = line(app);
    let mut grab = line.and_then(|l| hit(app, l, at, reach));
    if let (None, Some(l)) = (grab, line.filter(|l| l.is_near(at, reach))) {
        grab = Some(Grab::Stop(add_stop(app, l, at)));
    }
    let Some(grab) = grab else {
        app.tools.gradient_start = Some(at);
        return;
    };
    if let Some(i) = stop_of(app, grab) {
        app.gradients.selected = i;
    }
    if let Some(link) = &mut app.tools.gradient_link {
        link.grab = Some(grab);
        link.stop_picked = matches!(grab, Grab::Stop(_));
    }
}

fn drag(app: &mut PhotogonApp, ctx: &Context, at: (f32, f32), snap: bool) {
    if let Some(from) = app.tools.gradient_start {
        let to = fill::constrain(from, at, snap);
        let line = Line { a: from, b: to };
        if line.length() < 1.0 {
            return;
        }
        app.tools.gradient_start = None;
        if app.tools.gradient_link.is_some() {
            // A new line for the gradient that is already there.
            lay(app, line);
        } else {
            new_layer(app, line);
            sync(app, ctx);
        }
        if let Some(link) = &mut app.tools.gradient_link {
            link.grab = Some(Grab::End);
        }
        return;
    }
    let grab = app.tools.gradient_link.as_ref().and_then(|l| l.grab);
    let (Some(grab), Some(line)) = (grab, line(app)) else {
        return;
    };
    match grab {
        Grab::Stop(i) => move_stop(app, line, i, at),
        Grab::Start => lay(app, Line { a: at, ..line }),
        Grab::End => {
            let b = fill::constrain(line.a, at, snap);
            lay(app, Line { b, ..line });
        }
    }
}

/// Makes the fill layer. The selection becomes its mask.
fn new_layer(app: &mut PhotogonApp, line: Line) {
    let place = GradientFill::default();
    let shape = app.tools.options.gradient_shape;
    let mut look = wanted(app, &GradientFill { shape, ..place });
    let Some(tab) = app.tab_mut() else {
        return;
    };
    tab.finish_gesture();
    tab.begin_gesture("Gradient");
    let doc = &mut tab.doc;
    look.fill = look.fill.along(doc.canvas(), line.a, line.b);
    let name = doc.unique_name("Gradient Fill");
    let kind = LayerKind::Fill(Box::new(Fill::Gradient(look.fill)));
    let mut layer = Layer::new(doc.allocate_id(), name, kind);
    (layer.props.opacity, layer.props.blend) = (look.opacity, look.blend);
    let id = doc.insert_above_active(layer);
    if doc.selection.is_some() && add_mask(doc, id, MaskStart::RevealSelection) {
        photogon_core::select::deselect(doc);
    }
}

/// True when Delete means the stop picked on the canvas.
pub fn owns_delete(app: &PhotogonApp) -> bool {
    let picked = |l: &Link| l.stop_picked && l.agreed.fill.ramp.stops.len() > 2;
    app.tools.gradient_link.as_ref().is_some_and(picked)
}

/// Delete takes away the stop picked on the canvas. True if there was one.
pub fn delete_stop(app: &mut PhotogonApp) -> bool {
    let mut ramp = current(app).ramp;
    if !owns_delete(app) || !ramp.remove(app.gradients.selected) {
        return false;
    }
    set_ramp(app, ramp);
    app.gradients.selected = app.gradients.selected.saturating_sub(1);
    if let Some(link) = &mut app.tools.gradient_link {
        link.stop_picked = false;
    }
    true
}
