//! Smoothing on the canvas: the line goes on while the pointer rests, and
//! the string of Pulled String Mode is shown.

use egui::{Painter, Stroke, Ui};
use photogon_core::paint::{BrushSettings, Smooth};

use crate::app::PhotogonApp;
use crate::canvas::view::View;
use crate::theme;

/// While the button is held, paint goes on building up under the pointer (an
/// airbrush) and the line catches up with it.
pub fn tick(app: &mut PhotogonApp, ui: &Ui) {
    if !app.tools.pressed {
        return;
    }
    let (seconds, moved) = ui.input(|i| (i.stable_dt, i.pointer.velocity().length() > 0.0));
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    let mut again = false;
    if let Some(stroke) = &mut app.tools.stroke {
        if stroke.is_airbrush() {
            stroke.hold(&mut tab.doc, seconds);
            again = true;
        }
        again |= !moved && stroke.rest(&mut tab.doc, seconds);
        again |= moved;
    }
    if let Some(mixer) = &mut app.tools.mixer {
        again |= moved || mixer.rest(&mut tab.doc, seconds);
    }
    if again {
        ui.ctx().request_repaint();
    }
}

/// The string from the brush to the pointer.
pub fn show(app: &PhotogonApp, painter: &Painter, view: View) {
    let string = match (&app.tools.stroke, &app.tools.mixer) {
        (Some(s), _) => s.string().map(|_| s.ends()),
        (_, Some(m)) => m.string(),
        _ => None,
    };
    let Some((brush, pointer)) = string else {
        return;
    };
    let ends = [brush, pointer].map(|p| view.to_screen(egui::pos2(p.0, p.1)));
    painter.line_segment(ends, Stroke::new(3.0, egui::Color32::from_black_alpha(90)));
    painter.line_segment(ends, Stroke::new(1.2, theme::mark()));
    painter.circle_filled(ends[0], 2.5, theme::mark());
}

/// The ways of smoothing, as tick boxes.
pub fn ways(ui: &mut Ui, b: &mut BrushSettings) {
    let Smooth {
        pulled,
        catch_up,
        at_end,
        zoom,
    } = &mut b.smooth;
    ui.checkbox(pulled, "Pulled String Mode")
        .on_hover_text("Paint only while the string is taut. Moves inside its reach leave no mark");
    ui.add_enabled(!*pulled, egui::Checkbox::new(catch_up, "Stroke Catch-up"))
        .on_hover_text("The line goes on to the pointer while that rests");
    ui.checkbox(at_end, "Catch-up on Stroke End")
        .on_hover_text("The line goes on to where the button was let go");
    ui.checkbox(zoom, "Adjust for Zoom")
        .on_hover_text("Smooths less the closer you look");
}
