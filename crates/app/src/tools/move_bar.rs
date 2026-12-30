//! The Move tool's options bar.

use egui::{ComboBox, Popup, Ui};

use crate::app::PhotogonApp;
use crate::commands::Command as C;
use crate::icons::{self, Icon};
use crate::menus::items;
use crate::panels::named;
use crate::settings::shortcut_text;

/// The line-up buttons, in Photoshop's order.
const ALIGN: [(C, Icon); 6] = [
    (C::AlignLeft, Icon::AlignLeft),
    (C::AlignHCenter, Icon::AlignMiddle),
    (C::AlignRight, Icon::AlignRight),
    (C::AlignTop, Icon::AlignTop),
    (C::AlignVCenter, Icon::AlignCenter),
    (C::AlignBottom, Icon::AlignBottom),
];
const SPACE: [(C, Icon); 2] = [
    (C::DistributeVSpacing, Icon::SpaceDown),
    (C::DistributeHSpacing, Icon::SpaceAcross),
];

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let o = &mut app.tools.options;
    ui.checkbox(&mut o.move_auto_select, "Auto-Select:")
        .on_hover_text(crate::settings::keys(
            "A click picks the layer under the pointer. Off: hold Ctrl to pick one",
        ));
    let name = |group| if group { "Group" } else { "Layer" };
    let combo = ComboBox::from_id_salt("auto-select-what")
        .width(64.0)
        .selected_text(name(o.move_auto_group))
        .show_ui(ui, |ui| {
            for group in [false, true] {
                ui.selectable_value(&mut o.move_auto_group, group, name(group));
            }
        });
    named::combo(combo.response, "What Auto-Select picks");
    let tip = "A box with handles around what would move. Grab a handle, or drag just outside a \
               corner, to begin Free Transform.";
    ui.checkbox(&mut o.transform.controls, "Show Transform Controls")
        .on_hover_text(tip);
    ui.separator();
    ui.spacing_mut().item_spacing.x = 3.0;
    for (n, (command, icon)) in ALIGN.into_iter().chain(SPACE).enumerate() {
        if n == 3 || n == 6 {
            ui.add_space(8.0);
        }
        run_button(app, ui, command, icon);
    }
    let more = icons::button(ui, Icon::More, "Align and Distribute", false, 26.0);
    Popup::menu(&more).show(|ui| {
        ui.weak("Align");
        items(app, ui, &ALIGN.map(|a| a.0));
        ui.separator();
        ui.weak("Distribute");
        items(app, ui, &[C::DistributeVCenters, C::DistributeHCenters]);
        items(app, ui, &[C::DistributeVSpacing, C::DistributeHSpacing]);
        ui.separator();
        ui.weak("One layer lines up with the selection or the canvas.");
    });
}

/// A picture that runs a command, with its name and shortcut as tooltip.
fn run_button(app: &mut PhotogonApp, ui: &mut Ui, command: C, icon: Icon) {
    let mut tip = command.label().to_owned();
    if let Some(keys) = app.keymap.first(command) {
        tip = format!("{tip} ({})", shortcut_text(ui.ctx(), keys));
    }
    ui.add_enabled_ui(command.enabled(app), |ui| {
        if icons::button(ui, icon, &tip, false, 26.0).clicked() {
            let ctx = ui.ctx().clone();
            app.run(&ctx, command);
        }
    });
}
