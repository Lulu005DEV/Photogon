//! The menu at each panel's top right: that panel's own commands. Close and
//! Close Tab Group are added below them by the dock.

mod colors;
mod document;
mod found;
mod typing;
mod views;

pub use found::PanelItem;

use egui::{Button, Ui};

use crate::app::PhotogonApp;
use crate::menus::ticked;
use crate::workspace::layout::PanelId;

/// Draws the panel's commands. False if the panel has none of its own.
pub fn show(app: &mut PhotogonApp, ui: &mut Ui, id: PanelId) -> bool {
    use PanelId as P;
    match id {
        P::Layers => document::layers(app, ui),
        P::Channels => document::channels(app, ui),
        P::Paths => document::paths(app, ui),
        P::History => document::history(app, ui),
        P::LayerComps => document::comps(app, ui),
        P::Notes => document::notes(app, ui),
        P::Colour => colors::color(app, ui),
        P::Swatches => colors::swatches(app, ui),
        P::Gradients => colors::gradients(app, ui),
        P::Patterns => colors::patterns(app, ui),
        P::Brushes => colors::brushes(app, ui),
        P::BrushSettings => colors::brush_settings(app, ui),
        P::Styles => colors::styles(app, ui),
        P::Shapes => colors::shapes(app, ui),
        P::ToolPresets => colors::tool_presets(app, ui),
        P::Character => typing::character(app, ui),
        P::Paragraph => typing::paragraph(app, ui),
        P::Info => views::info(app, ui),
        P::Histogram => views::histogram(app, ui),
        P::Navigator => views::navigator(app, ui),
        P::Actions => views::actions(app, ui),
        P::Timeline => views::timeline(app, ui),
        P::Properties => return crate::panels::adjust_new::version_menu(app, ui),
        P::Adjustments | P::CloneSource | P::Glyphs | P::Measurements | P::TypeStyles => {
            return false;
        }
    }
    true
}

/// A plain entry. True when it was chosen; the menu is closed.
fn entry(ui: &mut Ui, on: bool, name: &str) -> bool {
    let clicked = ui.add_enabled(on, Button::new(name)).clicked();
    if clicked {
        ui.close();
    }
    clicked
}

/// An entry with a tick while `on`.
fn tick(ui: &mut Ui, on: bool, name: &str) -> bool {
    let clicked = ticked(ui, true, on, name, Button::new(name)).clicked();
    if clicked {
        ui.close();
    }
    clicked
}

/// A submenu that lists names; gives back the one chosen.
fn pick(ui: &mut Ui, name: &str, list: &[String]) -> Option<usize> {
    let mut chosen = None;
    ui.add_enabled_ui(!list.is_empty(), |ui| {
        ui.menu_button(name, |ui| {
            for (i, item) in list.iter().enumerate() {
                if ui.button(item).clicked() {
                    chosen = Some(i);
                }
            }
        });
    });
    if chosen.is_some() {
        ui.close();
    }
    chosen
}
