//! Table-driven filters, run from the Filter menu or the command search.

use egui::Context;
use photogon_core::filter::Filter;
use photogon_core::filter::fx::{Ctl, Fx, FxKind};

use super::effects;
use crate::app::PhotogonApp;
use crate::dialogs::Dialog;

/// Whether the filter can run now: a pixel layer (or a mask) is active, or a
/// smart object that takes it as a smart filter. Indexed and Bitmap pictures
/// have no free choice of colour, so they are left out.
pub fn enabled(app: &PhotogonApp, kind: FxKind) -> bool {
    let fits = app
        .tab()
        .is_none_or(|t| super::gate::filter_reason(kind, &t.doc).is_none());
    fits && (effects::has_target(app)
        || effects::smart_layer(app)
        || super::pixels_first::offers_fx(app))
}

impl PhotogonApp {
    pub fn run_fx(&mut self, ctx: &Context, kind: FxKind) {
        if !enabled(self, kind) {
            return;
        }
        if super::pixels_first::ask_fx(self, kind) {
            return;
        }
        // Those with a window of their own work on pixels; a mask gets the
        // simpler one.
        let on_mask = self.tab().is_some_and(|t| t.mask_target().is_some());
        if !on_mask && crate::stage::large::has(kind) {
            return crate::stage::large::begin(self, kind);
        }
        if !on_mask && kind == FxKind::Displace {
            self.dialog = Some(Dialog::Displace(Box::default()));
            return;
        }
        let title = kind.label().trim_end_matches('…');
        let spec = kind.spec();
        let immediate = spec.params.is_empty() || spec.instant;
        let mut fx = new_fx(kind, self.foreground, self.background);
        if spec.instant {
            reseed(&mut fx);
        }
        self.start_filter(ctx, title, Filter::Fx(fx), immediate);
    }
}

/// Another pattern each time, as a filter without a window has no button for
/// it.
fn reseed(fx: &mut Fx) {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let seed = now.map_or(1, |d| d.subsec_millis());
    for (value, param) in fx.values.iter_mut().zip(fx.kind.spec().params) {
        if matches!(param.ctl, Ctl::Seed) {
            *value = seed as f32;
        }
    }
}

/// A filter with its starting settings. Clouds and the like start from the
/// current colours, as in Photoshop; the dialog can change them.
pub fn new_fx(kind: FxKind, foreground: [u8; 4], background: [u8; 4]) -> Fx {
    let mut fx = Fx::new(kind);
    if kind.spec().palette {
        let rgb = |c: [u8; 4]| [c[0], c[1], c[2]].map(|v| f32::from(v) / 255.0);
        fx.values[..3].copy_from_slice(&rgb(foreground));
        fx.values[3..6].copy_from_slice(&rgb(background));
    }
    fx
}
