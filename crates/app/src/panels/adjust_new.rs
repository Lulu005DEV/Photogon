//! The controls of Light, Color and Vibrance, Clarity and Dehaze, and Grain,
//! and going back and forth between the first two and their older forms.

use egui::{Button, Ui};
use photogon_core::LayerKind;
use photogon_core::adjust::{Adjustment, ClarityDehaze, ColorVibrance, Grain, Light};

use super::adjust::slider;
use super::adjust_session::{Pick, Session};
use super::adjusting::{change, on_show};
use crate::app::PhotogonApp;
use crate::icons::{self, Icon};

pub fn light(ui: &mut Ui, l: &mut Light) {
    slider(ui, "Exposure", &mut l.exposure, -5.0, 5.0);
    for (name, v) in [
        ("Contrast", &mut l.contrast),
        ("Highlights", &mut l.highlights),
        ("Shadows", &mut l.shadows),
        ("Whites", &mut l.whites),
        ("Blacks", &mut l.blacks),
    ] {
        slider(ui, name, v, -100, 100);
    }
}

pub fn color(ui: &mut Ui, c: &mut ColorVibrance, s: &mut Session) {
    ui.horizontal(|ui| {
        let on = s.pick == Some(Pick::Balance);
        let tip = "White balance: click something in the picture that should be gray";
        if icons::button(ui, Icon::Eyedropper, tip, on, 24.0).clicked() {
            s.pick = (!on).then_some(Pick::Balance);
        }
        ui.weak("White balance");
        let moved = (c.temperature, c.tint) != (0, 0);
        if ui.add_enabled(moved, Button::new("As shot")).clicked() {
            (c.temperature, c.tint) = (0, 0);
        }
    });
    for (name, v) in [
        ("Temperature", &mut c.temperature),
        ("Tint", &mut c.tint),
        ("Vibrance", &mut c.vibrance),
        ("Saturation", &mut c.saturation),
    ] {
        slider(ui, name, v, -100, 100);
    }
}

pub fn clarity(ui: &mut Ui, c: &mut ClarityDehaze) {
    slider(ui, "Clarity", &mut c.clarity, -100, 100);
    slider(ui, "Dehaze", &mut c.dehaze, -100, 100);
}

pub fn grain(ui: &mut Ui, g: &mut Grain) {
    slider(ui, "Amount", &mut g.amount, 0, 100);
    slider(ui, "Size", &mut g.size, 0.5, 20.0);
    slider(ui, "Roughness", &mut g.roughness, 0, 100);
    if ui
        .button("Another pattern")
        .on_hover_text("The same grain, laid out differently")
        .clicked()
    {
        g.seed = g.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    }
}

/// The two forms an adjustment comes in: what the choice is called, whether
/// this is the older form, and the other form as it starts.
pub fn versions(a: &Adjustment) -> Option<(&'static str, bool, Adjustment)> {
    const LIGHT: &str = "Light Version";
    const COLOR: &str = "Color and Vibrance Version";
    Some(match a {
        Adjustment::Light(l) => (
            LIGHT,
            false,
            Adjustment::BrightnessContrast {
                brightness: 0,
                contrast: l.contrast.clamp(-50, 100),
                legacy: false,
            },
        ),
        Adjustment::BrightnessContrast { contrast, .. } => {
            let contrast = (*contrast).clamp(-100, 100);
            let light = Light {
                contrast,
                ..Light::default()
            };
            (LIGHT, true, Adjustment::Light(light))
        }
        Adjustment::ColorVibrance(c) => (
            COLOR,
            false,
            Adjustment::Vibrance {
                vibrance: c.vibrance,
                saturation: c.saturation,
            },
        ),
        &Adjustment::Vibrance {
            vibrance,
            saturation,
        } => {
            let color = ColorVibrance {
                vibrance,
                saturation,
                ..ColorVibrance::default()
            };
            (COLOR, true, Adjustment::ColorVibrance(color))
        }
        _ => return None,
    })
}

/// The choice between the newer and the older form of some adjustments.
pub fn version(ui: &mut Ui, now: &mut Adjustment) -> bool {
    let Some((name, old, other)) = versions(now) else {
        return false;
    };
    let mut legacy = old;
    ui.horizontal(|ui| {
        ui.weak("Version");
        ui.selectable_value(&mut legacy, false, "Current");
        ui.selectable_value(&mut legacy, true, "Legacy")
            .on_hover_text(name);
    });
    if legacy != old {
        *now = other;
    }
    legacy != old
}

/// The same choice in the panel's own menu.
pub fn version_menu(app: &mut PhotogonApp, ui: &mut Ui) -> bool {
    let found = on_show(app).and_then(|id| {
        let layer = app.tab()?.doc.layer(id)?;
        let LayerKind::Adjustment(a) = &layer.props.kind else {
            return None;
        };
        Some((id, versions(a)?))
    });
    let Some((id, (name, old, other))) = found else {
        return false;
    };
    ui.menu_button(name, |ui| {
        for (legacy, label) in [(false, "Current"), (true, "Legacy")] {
            if ui.radio(old == legacy, label).clicked() && old != legacy {
                change(app, id, other.clone());
                ui.close();
            }
        }
    });
    true
}
