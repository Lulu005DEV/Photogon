//! The options bar during Quick Compare.

use egui::{Align, Button, Key, Layout as Flow, Ui};

use super::{Layout, same_canvas};
use crate::app::PhotogonApp;
use crate::icons::{self, Icon};

const MOVED: &str = "\nNot for this picture: its canvas has another size than when it was opened.";

/// Draws the bar while Quick Compare is on for the picture in front. False
/// when it is off, and the bar belongs to the tool.
pub fn show(app: &mut PhotogonApp, ui: &mut Ui) -> bool {
    let Some(tab) = app.tabs.get(app.current) else {
        return false;
    };
    let whole = same_canvas(&tab.opened, &tab.doc);
    let Some(c) = app.workspace.compare.as_mut().filter(|c| c.tab == tab.id) else {
        return false;
    };
    let mut done = !app.tools.elsewhere && ui.input(|i| i.key_pressed(Key::Escape));
    ui.horizontal_centered(|ui| {
        ui.label("Quick Compare");
        ui.separator();
        for (icon, layout, tip) in [
            (Icon::CompareAcross, Layout::LeftRight, "Left/Right"),
            (Icon::CompareDown, Layout::TopBottom, "Top/Bottom"),
            (Icon::CompareSingle, Layout::Single, "Single View"),
        ] {
            let usable = whole || layout == Layout::Single;
            let tip = if usable {
                tip.to_owned()
            } else {
                format!("{tip}{MOVED}")
            };
            ui.add_enabled_ui(usable, |ui| {
                if icons::button(ui, icon, &tip, c.layout == layout, 26.0).clicked() {
                    c.layout = layout;
                }
            });
        }
        if c.layout == Layout::Single {
            ui.separator();
            ui.selectable_value(&mut c.before, true, "Before");
            ui.selectable_value(&mut c.before, false, "After");
        }
        ui.with_layout(Flow::right_to_left(Align::Center), |ui| {
            let tip = "Leave Quick Compare (Escape)";
            done |= ui.add(Button::new("Done")).on_hover_text(tip).clicked();
        });
    });
    if done {
        app.workspace.compare = None;
    }
    true
}
