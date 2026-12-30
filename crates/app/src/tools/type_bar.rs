//! The options bar of the Type tools.

use egui::Ui;

use super::text_format::{self, Change};
use super::{Tool, finish_text};
use crate::app::PhotogonApp;
use crate::color_picker::color_box;
use crate::commands::Command;
use crate::icons::{self, Icon, typing};
use crate::panels::text::controls;
use crate::panels::type_fields::Measure;
use crate::workspace::layout::PanelId;

/// Turns the text on show between lines and columns, or the tool itself when
/// there is no text to turn.
fn orientation(app: &mut PhotogonApp, ui: &mut Ui) {
    let tip = "Switch between horizontal and vertical text";
    if !icons::prim_button(ui, typing::ORIENTATION, tip, false, 26.0).clicked() {
        return;
    }
    if let Some(shown) = text_format::shown(app) {
        let change = Change {
            vertical: Some(!shown.spec.vertical),
            ..Change::default()
        };
        return text_format::apply(app, shown.id, &change);
    }
    let next = match app.tools.current {
        Tool::Text => Tool::VerticalText,
        Tool::VerticalText => Tool::Text,
        Tool::TypeMask => Tool::VerticalTypeMask,
        _ => Tool::TypeMask,
    };
    app.tools.select(next);
}

/// Settings for the text being edited or chosen, and for the next text.
pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let fonts = app.fonts.clone();
    let measure = Measure::of(app);
    orientation(app, ui);
    match text_format::shown(app) {
        Some(shown) => {
            let mut view = shown.view.clone();
            controls(ui, "bar", &mut view, &fonts, measure);
            color_box(ui, "Text color", &mut view.color).on_hover_text("Text color");
            let change = Change::between(&shown.view, &view);
            if !change.is_empty() {
                change.remember(&mut app.tools.options);
                text_format::apply(app, shown.id, &change);
            }
        }
        None => {
            let o = &mut app.tools.options.text;
            controls(ui, "bar", o, &fonts, measure);
            color_box(ui, "Text color", &mut app.foreground).on_hover_text("Text color");
        }
    }
    let warp = Command::TextWarp;
    ui.add_enabled_ui(warp.enabled(app), |ui| {
        let tip = "Warp Text… Bends the text of this layer";
        if icons::prim_button(ui, typing::WARP, tip, false, 26.0).clicked() {
            app.open_warp_text();
        }
    });
    crate::panels::dynamic_text::buttons(app, ui, 26.0);
    let open = app.panel_visible(PanelId::Character);
    let tip = "Character panel";
    if icons::prim_button(ui, typing::PANEL, tip, open, 26.0).clicked() {
        app.toggle_panel(PanelId::Character);
    }
}

/// Cancel and commit, at the right end of the bar. Laid out right to left.
pub fn finish_buttons(app: &mut PhotogonApp, ui: &mut Ui) {
    if icons::button(ui, Icon::Tick, "Done (Ctrl+Enter)", false, 26.0).clicked() {
        finish_text(app);
    }
    if icons::button(ui, Icon::Forbid, "Cancel (Esc)", false, 26.0).clicked() {
        super::cancel_text(app);
    }
}
