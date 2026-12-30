//! The Dynamic Text buttons, which are in the options bar, the task bar and
//! Properties, and the settings of its line.

use egui::Ui;
use photogon_core::LayerId;
use photogon_core::doc::{Dynamic, DynamicShape, LayerKind, LineSide, TextSpec};

use crate::app::PhotogonApp;
use crate::commands::dynamic_text::bend;
use crate::icons::{self, Icon};
use crate::tools::{spec_of, update_text};

fn picture(shape: DynamicShape) -> Icon {
    match shape {
        DynamicShape::Circle => Icon::DynamicCircle,
        DynamicShape::Arch => Icon::DynamicArch,
        DynamicShape::Bow => Icon::DynamicBow,
    }
}

/// The text layer that is picked or being typed in.
pub fn target(app: &PhotogonApp) -> Option<LayerId> {
    let layer = app.tab()?.doc.active_layer()?;
    let text = matches!(layer.props.kind, LayerKind::Text(_)) && !layer.props.locks.pixels;
    text.then_some(layer.id)
}

/// Circle, Arch and Bow. The one in use is lit, and pressing it again makes
/// the text straight.
pub fn buttons(app: &mut PhotogonApp, ui: &mut Ui, side: f32) {
    let id = target(app);
    let spec = id.and_then(|id| spec_of(app, id));
    let now = spec.as_ref().and_then(TextSpec::dynamic);
    ui.add_enabled_ui(id.is_some(), |ui| {
        for shape in DynamicShape::ALL {
            let on = now.is_some_and(|d| d.shape == shape);
            let tip = if on {
                format!("Dynamic Text: {}. Click to make it straight", shape.label())
            } else {
                format!("Dynamic Text: {}", shape.label())
            };
            let clicked = icons::button(ui, picture(shape), &tip, on, side).clicked();
            if let (true, Some(id)) = (clicked, id) {
                bend(app, id, (!on).then_some(shape));
            }
        }
    });
}

/// Where the text stands on its line and which way it runs.
fn line(app: &mut PhotogonApp, ui: &mut Ui, id: LayerId, flip: bool, now: Dynamic) {
    let (mut next, mut back) = (now, flip);
    ui.horizontal(|ui| {
        ui.label("Line");
        for side in LineSide::ALL {
            ui.selectable_value(&mut next.side, side, side.label());
        }
    });
    ui.horizontal(|ui| {
        ui.checkbox(&mut back, "Other direction");
        let whole = next.span == [0.0, 1.0];
        if ui
            .add_enabled(!whole, egui::Button::new("Whole line"))
            .on_hover_text("Lets the text use all of its line again")
            .clicked()
        {
            next.span = [0.0, 1.0];
        }
    });
    if next != now || back != flip {
        update_text(app, id, |s| {
            if let Some(p) = &mut s.on_path {
                (p.dynamic, p.flip) = (Some(next), back);
            }
        });
    }
}

/// The section in Properties.
pub fn show(app: &mut PhotogonApp, ui: &mut Ui, id: LayerId) {
    ui.horizontal(|ui| {
        ui.label("Dynamic Text");
        buttons(app, ui, 24.0);
    });
    let Some(spec) = spec_of(app, id) else {
        return;
    };
    if let Some((path, d)) = spec.on_path.as_ref().and_then(|p| Some((p, p.dynamic?))) {
        line(app, ui, id, path.flip, d);
        ui.weak("The text sizes itself. Path Selection moves its ends, Direct Selection bends its line.");
    }
    if spec.text_box().is_some() {
        let mut fit = spec.fit_box;
        if ui
            .checkbox(&mut fit, "Resize text to fit its box")
            .changed()
        {
            update_text(app, id, |s| s.fit_box = fit);
        }
    }
}
