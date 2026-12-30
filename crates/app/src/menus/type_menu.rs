//! The Type menu.

use egui::Ui;
use photogon_core::doc::{AntiAlias, CharStyle};

use super::{gutter, item, items, named, ticked, window};
use crate::app::PhotogonApp;
use crate::commands::Command;
use crate::panels::text_features::switches;
use crate::tools::text_format::{Change, apply, shown_or_next};
use crate::workspace::layout::PanelId;

const PANELS: [PanelId; 4] = [
    PanelId::Character,
    PanelId::Paragraph,
    PanelId::Glyphs,
    PanelId::TypeStyles,
];

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    use Command as C;
    gutter(ui);
    ui.menu_button("Panels", |ui| {
        gutter(ui);
        window::panel_switches(app, ui, &PANELS);
    });
    ui.separator();
    ui.menu_button("Anti-Alias", |ui| smoothing(app, ui));
    ui.menu_button("Orientation", |ui| orientation(app, ui));
    ui.menu_button("OpenType", |ui| features(app, ui));
    ui.separator();
    items(app, ui, &[C::TextToWorkPath, C::TextToShape]);
    named(app, ui, C::Rasterize, "Rasterize Type Layer");
    items(app, ui, &[C::TextToPoint, C::TextToParagraph]);
    ui.separator();
    items(
        app,
        ui,
        &[C::TextWarp, C::TextAttachPath, C::TextDetachPath],
    );
    ui.separator();
    items(app, ui, &[C::FindReplaceText, C::CheckSpelling]);
    item(app, ui, C::PasteLorem);
}

fn smoothing(app: &mut PhotogonApp, ui: &mut Ui) {
    gutter(ui);
    let shown = shown_or_next(app);
    for (mode, name) in AntiAlias::ALL {
        let on = shown.spec.anti_alias == mode;
        if ticked(ui, true, on, name, egui::Button::new(name)).clicked() {
            let change = Change {
                anti_alias: Some(mode),
                ..Change::default()
            };
            apply(app, shown.id, &change);
            ui.close();
        }
    }
}

fn orientation(app: &mut PhotogonApp, ui: &mut Ui) {
    gutter(ui);
    let shown = shown_or_next(app);
    for (vertical, name) in [(false, "Horizontal"), (true, "Vertical (basic)")] {
        let on = shown.spec.vertical == vertical;
        if ticked(ui, true, on, name, egui::Button::new(name)).clicked() {
            let change = Change {
                vertical: Some(vertical),
                ..Change::default()
            };
            apply(app, shown.id, &change);
            ui.close();
        }
    }
    ui.separator();
    let (name, on) = ("Standard Vertical Roman Alignment", !shown.spec.sideways);
    let tip = "Letters stand upright in vertical type. Without it they lie on their side";
    let vertical = shown.spec.vertical;
    if ticked(ui, vertical, on, name, egui::Button::new(name))
        .on_hover_text(tip)
        .clicked()
    {
        let change = Change {
            sideways: Some(on),
            ..Change::default()
        };
        apply(app, shown.id, &change);
        ui.close();
    }
}

fn features(app: &mut PhotogonApp, ui: &mut Ui) {
    gutter(ui);
    let shown = shown_or_next(app);
    let mut features = None;
    for (name, on, next) in switches(&shown.style) {
        if ticked(ui, true, on, name, egui::Button::new(name)).clicked() {
            features = Some(next);
            ui.close();
        }
    }
    if features.is_some() {
        let change = Change {
            chars: CharStyle {
                features,
                ..CharStyle::default()
            },
            ..Change::default()
        };
        apply(app, shown.id, &change);
    }
}
