//! What the middle of the Layer Style window shows for each page.

use photogon_core::fill::Pattern;

use super::{Page, StyleDialog, controls_more, list};
use crate::app::PhotogonApp;
use crate::panels::styles;

/// What the middle of the window shows.
pub fn page(app: &mut PhotogonApp, ui: &mut egui::Ui, d: &mut StyleDialog, library: &[Pattern]) {
    let title = match d.page {
        Page::Styles => "Styles".to_owned(),
        Page::Blending => "Blending Options".to_owned(),
        Page::Contour => "Contour".to_owned(),
        Page::Texture => "Texture".to_owned(),
        Page::Effect(kind, i) => kind.name(i, kind.count(&d.fx)),
    };
    ui.heading(title);
    match d.page {
        Page::Styles => {
            if let Some(style) = styles::choose(app, ui) {
                d.fx = style;
            }
        }
        Page::Blending => d.blend.controls(ui),
        Page::Contour => {
            if let Some(b) = &mut d.fx.bevel {
                controls_more::bevel_contour(ui, b);
            }
        }
        Page::Texture => {
            if let Some(t) = d.fx.bevel.as_mut().and_then(|b| b.texture.as_mut()) {
                controls_more::bevel_texture(ui, t, library);
            }
        }
        Page::Effect(kind, i) if kind.count(&d.fx) <= i => {
            ui.weak("Tick this effect on the left to add it.");
        }
        Page::Effect(kind, i) => {
            list::controls(ui, &mut d.fx, (kind, i), &mut d.light, library);
        }
    }
}
