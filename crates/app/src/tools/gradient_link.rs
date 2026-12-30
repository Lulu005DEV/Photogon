//! The fill layer the Gradient tool is working on, and keeping it in step
//! with the options bar and the Gradients panel.

use egui::Context;
use photogon_core::blend::BlendMode;
use photogon_core::fill::{ColorRamp, Fill, GradientFill};
use photogon_core::{LayerId, LayerKind};

use super::gradient::{Grab, Line, current, set_ramp};
use super::gradient_fill::stop_box;
use super::{Options, Tool};
use crate::app::PhotogonApp;
use crate::color_picker;

/// A fill layer as the tool shows it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Look {
    pub fill: GradientFill,
    pub opacity: f32,
    pub blend: BlendMode,
}

/// The options that a layer's gradient takes the place of.
#[derive(Clone)]
struct Before {
    ramp: Option<ColorRamp>,
    reverse: bool,
    fade: bool,
}

/// The fill layer the tool is working on.
pub struct Link {
    tab: u64,
    layer: LayerId,
    /// What the layer and the options last agreed on.
    pub(super) agreed: Look,
    before: Before,
    pub(super) grab: Option<Grab>,
    /// A stop was picked on the canvas, so Delete means the stop.
    pub(super) stop_picked: bool,
}

/// The active layer, if it is a gradient fill that can be changed.
fn active(app: &PhotogonApp) -> Option<(u64, LayerId, Look)> {
    let free = app.tools.current == Tool::Gradient && !app.tools.options.gradient_classic;
    let tab = app.tab().filter(|_| free && app.preview.is_none())?;
    let layer = tab.doc.active_layer()?;
    let locked = layer.props.locks.pixels || !layer.props.visible;
    let LayerKind::Fill(fill) = &layer.props.kind else {
        return None;
    };
    let Fill::Gradient(g) = fill.as_ref() else {
        return None;
    };
    let look = Look {
        fill: g.clone(),
        opacity: layer.props.opacity,
        blend: layer.props.blend,
    };
    // With its mask picked, the tool draws on the mask instead.
    let on_mask = tab.mask_of == Some(layer.id);
    (!locked && !on_mask).then_some((tab.id, layer.id, look))
}

/// The line on show, in canvas pixels.
pub fn line(app: &PhotogonApp) -> Option<Line> {
    let link = app.tools.gradient_link.as_ref()?;
    let (a, b) = link.agreed.fill.line(app.tab()?.doc.canvas());
    Some(Line { a, b })
}

/// The options as a fill laid where `place` is.
pub(super) fn wanted(app: &PhotogonApp, place: &GradientFill) -> Look {
    let g = current(app);
    let o = &app.tools.options;
    Look {
        fill: GradientFill {
            // `current` has turned a reversed ramp round; here the layer
            // keeps the ramp and says that it is reversed.
            ramp: o.gradient_ramp.clone().unwrap_or(g.ramp),
            reverse: o.gradient_reverse && o.gradient_ramp.is_some(),
            shape: g.shape,
            dither: g.dither,
            ..place.clone()
        },
        opacity: g.opacity,
        blend: g.blend,
    }
}

fn show_in_options(o: &mut Options, look: &Look) {
    o.gradient_ramp = Some(look.fill.ramp.clone());
    o.gradient_reverse = look.fill.reverse;
    o.gradient_fade = false;
    o.gradient_shape = look.fill.shape;
    o.gradient_dither = look.fill.dither;
    o.gradient_opacity = look.opacity;
    o.gradient_blend = look.blend;
}

/// Keeps the layer and the options in step. Runs every frame.
pub fn sync(app: &mut PhotogonApp, ctx: &Context) {
    color_of_stop(app, ctx);
    let now = active(app);
    let same = matches!((&app.tools.gradient_link, &now),
        (Some(l), Some((tab, layer, _))) if l.tab == *tab && l.layer == *layer);
    if !same {
        release(app);
        if let Some((tab, layer, look)) = now {
            let o = &mut app.tools.options;
            let before = Before {
                ramp: o.gradient_ramp.clone(),
                reverse: o.gradient_reverse,
                fade: o.gradient_fade,
            };
            show_in_options(o, &look);
            app.gradients.selected = 0;
            app.tools.gradient_link = Some(Link {
                tab,
                layer,
                agreed: look,
                before,
                grab: None,
                stop_picked: false,
            });
        }
        return;
    }
    let (Some((_, _, look)), Some(link)) = (now, &app.tools.gradient_link) else {
        return;
    };
    if look != link.agreed {
        // Changed by Undo or in the Properties panel.
        show_in_options(&mut app.tools.options, &look);
        if let Some(link) = &mut app.tools.gradient_link {
            link.agreed = look;
        }
        return;
    }
    let mut next = wanted(app, &look.fill);
    if next.fill.shape != look.fill.shape
        && let Some(line) = line(app)
        && let Some(tab) = app.tab()
    {
        // Another type along the same line.
        next.fill = next.fill.along(tab.doc.canvas(), line.a, line.b);
    }
    if next != look {
        write(app, next);
    }
}

/// Lets go of the layer. The tool's own gradient comes back, unless another
/// was chosen meanwhile.
fn release(app: &mut PhotogonApp) {
    if let Some(link) = app.tools.gradient_link.take() {
        let o = &mut app.tools.options;
        o.gradient_ramp = link.before.ramp;
        o.gradient_reverse = link.before.reverse;
        o.gradient_fade = link.before.fade;
    }
}

impl super::Tools {
    /// The options to keep for next time: a layer's gradient that is only on
    /// show in them is left out.
    pub fn lasting_options(&self) -> Options {
        let mut o = self.options.clone();
        if let Some(link) = &self.gradient_link {
            o.gradient_ramp = link.before.ramp.clone();
            o.gradient_reverse = link.before.reverse;
            o.gradient_fade = link.before.fade;
        }
        o
    }
}

/// Puts a changed look on the linked layer, as part of one undo step.
fn write(app: &mut PhotogonApp, look: Look) {
    let Some(link) = &mut app.tools.gradient_link else {
        return;
    };
    let layer = link.layer;
    if look.fill.ramp != link.agreed.fill.ramp {
        let ramp = look.fill.ramp.clone();
        (link.before.ramp, link.before.reverse) = (Some(ramp), look.fill.reverse);
    }
    link.agreed = look.clone();
    let Some(tab) = app.tab_mut() else {
        return;
    };
    tab.begin_gesture("Edit Gradient");
    if let Some(l) = tab.doc.layer_mut(layer) {
        (l.props.opacity, l.props.blend) = (look.opacity, look.blend);
        l.props.kind = LayerKind::Fill(Box::new(Fill::Gradient(look.fill)));
    }
}

pub(super) fn lay(app: &mut PhotogonApp, line: Line) {
    let (Some(link), Some(tab)) = (&app.tools.gradient_link, app.tab()) else {
        return;
    };
    let canvas = tab.doc.canvas();
    let mut look = link.agreed.clone();
    look.fill = look.fill.along(canvas, line.a, line.b);
    write(app, look);
}

/// The color a stop was given in the Color Picker.
fn color_of_stop(app: &mut PhotogonApp, ctx: &Context) {
    let i = app.gradients.selected;
    let mut ramp = current(app).ramp;
    let Some(stop) = ramp.stops.get_mut(i) else {
        return;
    };
    if color_picker::deliver(ctx, stop_box(), &mut stop.color) {
        set_ramp(app, ramp);
    }
}
