//! Menu entries for the table-driven filters.

use egui::{Button, Ui};
use photogon_core::filter::fx::{FxKind, Group};

use crate::app::PhotogonApp;
use crate::commands::{fx, gate, reasons};

/// One filter as a menu entry, greyed out when it cannot run.
pub fn fx_item(app: &mut PhotogonApp, ui: &mut Ui, kind: FxKind) {
    let spec = kind.spec();
    let on = fx::enabled(app, kind);
    let mut response = ui.add_enabled(on, Button::new(kind.label()));
    if !on {
        let by_mode = app.tab().and_then(|t| gate::filter_reason(kind, &t.doc));
        let why = by_mode.or_else(|| reasons::on_layer(app));
        response = response.on_disabled_hover_text(why.unwrap_or_default());
    }
    if !spec.tip.is_empty() {
        response = response.on_hover_text(spec.tip);
    }
    if response.clicked() {
        let ctx = ui.ctx().clone();
        app.run_fx(&ctx, kind);
        ui.close();
    }
}

/// Every filter of a group, in table order.
pub fn fx_group(app: &mut PhotogonApp, ui: &mut Ui, group: Group) {
    for kind in FxKind::in_group(group) {
        fx_item(app, ui, kind);
    }
}

/// The filters of the Filter Gallery that belong to a submenu there is.
pub fn gallery_part(app: &mut PhotogonApp, ui: &mut Ui, name: &str) {
    let kinds = FxKind::ALL.iter().copied();
    let own: Vec<FxKind> = kinds
        .filter(|k| k.spec().gallery && k.spec().group.name() == name)
        .collect();
    if !own.is_empty() {
        ui.separator();
    }
    own.into_iter().for_each(|k| fx_item(app, ui, k));
}
