//! Drawing the waiting gradient: the preview, applying it, cancelling it.

use std::sync::Arc;

use egui::Context;
use photogon_core::fill::{ColorRamp, library};
use photogon_core::paint::gradient::{self, Gradient};

use super::gradient::Line;
use crate::app::PhotogonApp;

/// The gradient the options currently describe, in the colours of now.
pub fn current(app: &PhotogonApp) -> Gradient {
    let o = &app.tools.options;
    let mut ramp = o
        .gradient_ramp
        .clone()
        .unwrap_or_else(|| library::dynamic(app.foreground, app.background, o.gradient_fade));
    if o.gradient_reverse {
        ramp.reverse();
    }
    Gradient {
        shape: o.gradient_shape,
        ramp,
        opacity: o.gradient_opacity,
        dither: o.gradient_dither,
        blend: o.gradient_blend,
    }
}

/// Stores an edited ramp as the person's own gradient. Any reversing has
/// been built into it, so the Reverse box is cleared.
pub fn set_ramp(app: &mut PhotogonApp, ramp: ColorRamp) {
    app.tools.options.gradient_ramp = Some(ramp);
    app.tools.options.gradient_reverse = false;
}

/// Redraws the preview if anything it shows has changed.
pub fn refresh(app: &mut PhotogonApp, ctx: &Context) {
    let Some(s) = &app.gradient else {
        return;
    };
    if s.line.length() < 1.0 {
        return;
    }
    let (layer, Line { a, b }) = (s.layer, s.line);
    let g = current(app);
    let key = format!("{a:?}{b:?}{g:?}");
    if app.gradient.as_ref().is_some_and(|s| s.shown == key) {
        return;
    }
    if app.preview.is_none() && !app.begin_preview() {
        return;
    }
    if let Some(s) = &mut app.gradient {
        s.shown = key;
    }
    app.update_preview(
        ctx,
        Arc::new(move |doc| {
            gradient::apply(doc, layer, &g, a, b);
        }),
    );
}

/// Applies the waiting gradient to the picture as one undo step.
pub fn commit(app: &mut PhotogonApp) {
    let Some(s) = app.gradient.take() else {
        return;
    };
    app.cancel_preview();
    if s.line.length() < 1.0 {
        return;
    }
    let g = current(app);
    if let Some(tab) = app.tab_mut() {
        tab.edit("Gradient", |doc| {
            gradient::apply(doc, s.layer, &g, s.line.a, s.line.b)
        });
    }
}

pub fn cancel(app: &mut PhotogonApp) {
    app.gradient = None;
    app.cancel_preview();
}

/// Keys while a gradient waits: Enter applies, Escape drops it, Delete
/// removes the selected stop. True if the key was used.
pub fn key(app: &mut PhotogonApp, key: egui::Key) -> bool {
    use egui::Key;
    match key {
        Key::Enter => commit(app),
        Key::Escape => cancel(app),
        Key::Delete | Key::Backspace => {
            let mut ramp = current(app).ramp;
            if ramp.remove(app.gradients.selected) {
                set_ramp(app, ramp);
                app.gradients.selected = app.gradients.selected.saturating_sub(1);
            }
        }
        _ => return false,
    }
    true
}
