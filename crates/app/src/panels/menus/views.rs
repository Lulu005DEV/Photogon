//! Menus of Info, Histogram, Navigator, Actions and Timeline.

use egui::Ui;
use photogon_core::doc::MAX_FRAMES;

use super::{entry, tick};
use crate::app::PhotogonApp;
use crate::commands::Command as C;
use crate::dialogs::{Dialog, NameFor, PanelOptions};
use crate::menus::{gutter, item, items};
use crate::panels::histogram_state::Channel;
use crate::panels::timeline::controls;
use crate::panels::{actions as action_panel, histogram_state::Source};

pub fn info(app: &mut PhotogonApp, ui: &mut Ui) {
    if entry(ui, true, "Panel Options…") {
        let unit = app.settings.guides.ruler_unit;
        let options = PanelOptions::Info(app.settings.panels.clone(), unit);
        app.dialog = Some(Dialog::PanelOptions(options));
    }
}

pub fn histogram(app: &mut PhotogonApp, ui: &mut Ui) {
    gutter(ui);
    if entry(ui, app.tab().is_some(), "Refresh") {
        app.workspace.histogram.refresh();
    }
    ui.separator();
    let compact = app.settings.panels.histogram_compact;
    if tick(ui, compact, "Compact View") {
        app.settings.panels.histogram_compact = true;
    }
    if tick(ui, !compact, "Expanded View") {
        app.settings.panels.histogram_compact = false;
    }
    ui.separator();
    let list = app
        .tab()
        .map_or(Vec::new(), |t| Channel::list(&t.doc.info.mode));
    let state = &mut app.workspace.histogram;
    for (channel, name) in list {
        if tick(ui, state.channel == channel, name) {
            state.channel = channel;
        }
    }
    ui.separator();
    for (source, name) in [
        (Source::Entire, "Entire Image"),
        (Source::Layer, "Selected Layer"),
    ] {
        if tick(ui, state.source == source, name) {
            state.source = source;
        }
    }
}

const BOXES: [(&str, [u8; 3]); 6] = [
    ("Ember", [0xf2, 0x93, 0x3b]),
    ("Red", [0xff, 0x30, 0x30]),
    ("Green", [0x30, 0xd0, 0x50]),
    ("Blue", [0x40, 0x90, 0xff]),
    ("White", [0xff, 0xff, 0xff]),
    ("Black", [0x00, 0x00, 0x00]),
];

pub fn navigator(app: &mut PhotogonApp, ui: &mut Ui) {
    items(app, ui, &[C::ZoomIn, C::ZoomOut, C::ZoomFit, C::ZoomActual]);
    ui.separator();
    ui.menu_button("View Box Color", |ui| {
        gutter(ui);
        for (name, rgb) in BOXES {
            if tick(ui, app.settings.panels.navigator_box == rgb, name) {
                app.settings.panels.navigator_box = rgb;
            }
        }
    });
}

pub fn actions(app: &mut PhotogonApp, ui: &mut Ui) {
    let chosen = action_panel::chosen(app);
    let recording = app.workspace.automation.recording.is_some();
    if recording {
        if entry(ui, true, "Stop Recording") {
            app.stop_recording();
        }
    } else if entry(ui, app.tab().is_some(), "Start Recording") {
        app.start_recording();
    }
    if entry(ui, chosen.is_some() && app.can_play(), "Play")
        && let Some(i) = chosen
    {
        let ctx = ui.ctx().clone();
        app.play_action(&ctx, i);
    }
    ui.separator();
    if entry(ui, chosen.is_some(), "Rename Action…")
        && let Some(i) = chosen
    {
        let name = app.settings.actions[i].name.clone();
        app.ask_name(NameFor::RenameAction(i), &name);
    }
    if entry(ui, chosen.is_some(), "Duplicate Action")
        && let Some(i) = chosen
    {
        action_panel::duplicate(app, i);
    }
    if entry(ui, chosen.is_some(), "Delete Action")
        && let Some(i) = chosen
    {
        action_panel::delete(app, i);
    }
    ui.separator();
    if entry(ui, true, "Load Actions…") {
        action_panel::load(app);
    }
    if entry(ui, !app.settings.actions.is_empty(), "Save Actions…") {
        action_panel::save(app);
    }
    ui.separator();
    item(app, ui, C::Batch);
}

pub fn timeline(app: &mut PhotogonApp, ui: &mut Ui) {
    let Some(tab) = app.tabs.get_mut(app.current) else {
        ui.weak("No document");
        return;
    };
    let state = &mut app.workspace.timeline;
    let count = tab.doc.extras.timeline.frames.len();
    let at = state.selected.min(count.saturating_sub(1));
    let room = count < MAX_FRAMES;
    if entry(ui, room, "New Frame") {
        controls::add(tab, state, if count == 0 { 0 } else { at + 1 });
    }
    if entry(ui, room && count > 0, "Duplicate Frame") {
        controls::duplicate(tab, state, at);
    }
    if entry(ui, count > 0, "Update Frame") {
        tab.edit("Update Frame", |doc| doc.update_frame(at));
    }
    if entry(ui, count > 0, "Delete Frame") {
        controls::delete(tab, state, at);
    }
    ui.separator();
    if entry(ui, !tab.doc.root().is_empty(), "Frames From Layers") {
        controls::from_layers(tab, state);
    }
}
