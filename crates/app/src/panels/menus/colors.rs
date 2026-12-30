//! Menus of the panels that hold things to paint with: colors, swatches,
//! gradients, patterns, brushes, styles, shapes and tool presets.

use egui::Ui;
use photogon_core::color::{BLACK, WHITE, to_hex};

use super::{entry, pick, tick};
use crate::app::PhotogonApp;
use crate::commands::Command as C;
use crate::dialogs::{Dialog, NameFor, SaveToolPreset};
use crate::menus::{gutter, item, items, named};
use crate::panels::color_spaces::Picker;
use crate::panels::{brushes as brush_panel, shapes as shape_panel, styles as style_panel};
use crate::patterns::PatternChoice;
use crate::tools::tool_presets as presets;
use crate::workspace::layout::PanelId;

pub fn color(app: &mut PhotogonApp, ui: &mut Ui) {
    gutter(ui);
    for (kind, name) in Picker::ALL {
        if tick(ui, app.tools.options.picker == kind, name) {
            app.tools.options.picker = kind;
        }
    }
    ui.separator();
    if entry(ui, true, "Copy Color's Hex Code") {
        let hex = to_hex(app.foreground);
        app.status = format!("{hex} copied.");
        ui.ctx().copy_text(hex);
    }
    if entry(ui, true, "Add to Swatches…") {
        app.ask_name(NameFor::Swatch, &to_hex(app.foreground));
    }
    ui.separator();
    if entry(ui, true, "Switch Foreground and Background") {
        std::mem::swap(&mut app.foreground, &mut app.background);
    }
    if entry(ui, true, "Default Colors") {
        (app.foreground, app.background) = (BLACK, WHITE);
    }
}

pub fn swatches(app: &mut PhotogonApp, ui: &mut Ui) {
    if entry(ui, true, "New Swatch…") {
        app.ask_name(NameFor::Swatch, &to_hex(app.foreground));
    }
    named(app, ui, C::ImportPresets, "Import Swatches…");
    ui.separator();
    ui.menu_button("Reset Swatches", |ui| {
        ui.weak("Your own swatches are removed.");
        if entry(ui, true, "Reset to the Starter Swatches")
            && let Some(note) = app.swatches.reset()
        {
            app.status = note;
        }
    });
}

pub fn gradients(app: &mut PhotogonApp, ui: &mut Ui) {
    if entry(ui, true, "New Gradient…") {
        app.ask_name(NameFor::Gradient, "");
    }
    let own: Vec<String> = app.gradients.saved.iter().map(|g| g.name.clone()).collect();
    if let Some(i) = pick(ui, "Delete Gradient", &own) {
        app.gradients.remove(&own[i]);
        app.status = format!("Gradient {} deleted.", own[i]);
    }
    named(app, ui, C::ImportPresets, "Import Gradients…");
    ui.separator();
    if entry(ui, true, "Foreground to Background") {
        app.tools.options.gradient_ramp = None;
        app.tools.options.gradient_fade = false;
    }
    if entry(ui, true, "Foreground to Transparent") {
        app.tools.options.gradient_ramp = None;
        app.tools.options.gradient_fade = true;
    }
}

pub fn patterns(app: &mut PhotogonApp, ui: &mut Ui) {
    items(app, ui, &[C::AddPattern, C::NewPatternTile]);
    let chosen = match &app.tools.options.pattern {
        PatternChoice::Saved(name) => Some(name.clone()),
        PatternChoice::Builtin(_) => None,
    };
    if entry(ui, chosen.is_some(), "Delete Pattern")
        && let Some(name) = chosen
    {
        app.patterns.remove(&name);
        app.tools.options.pattern = PatternChoice::default();
        app.status = format!("Pattern {name} deleted.");
    }
    named(app, ui, C::ImportPresets, "Import Patterns…");
    ui.separator();
    item(app, ui, C::DefinePattern);
}

pub fn brushes(app: &mut PhotogonApp, ui: &mut Ui) {
    let can_make = app.tools.brush_mut().is_some();
    if entry(ui, can_make, "New Brush…") {
        let name = app.brushes.free_name("Brush");
        app.ask_name(NameFor::Brush, &name);
    }
    let chosen = app.brushes.chosen.clone();
    let mine = chosen.filter(|n| app.brushes.contains(n));
    if entry(ui, mine.is_some(), "Rename Brush…")
        && let Some(name) = &mine
    {
        app.ask_name(NameFor::RenameBrush(name.clone()), name);
    }
    if entry(ui, mine.is_some(), "Delete Brush")
        && let Some(name) = &mine
    {
        brush_panel::delete(app, name);
    }
    ui.separator();
    items(
        app,
        ui,
        &[C::DefineBrushTip, C::ImportBrushes, C::ExportBrushes],
    );
    ui.separator();
    if entry(ui, true, "Brush Settings") {
        app.open_panel(PanelId::BrushSettings);
    }
}

pub fn brush_settings(app: &mut PhotogonApp, ui: &mut Ui) {
    let can_make = app.tools.brush_mut().is_some();
    if entry(ui, can_make, "New Brush…") {
        let name = app.brushes.free_name("Brush");
        app.ask_name(NameFor::Brush, &name);
    }
    item(app, ui, C::DefineBrushTip);
    ui.separator();
    if entry(ui, true, "Brushes") {
        app.open_panel(PanelId::Brushes);
    }
}

pub fn styles(app: &mut PhotogonApp, ui: &mut Ui) {
    if entry(ui, style_panel::has_style(app), "New Style…") {
        app.ask_name(NameFor::Style, "");
    }
    let mine = style_panel::mine(app);
    if entry(ui, mine.is_some(), "Delete Style")
        && let Some(name) = mine
    {
        style_panel::delete(app, &name);
    }
    named(app, ui, C::ImportPresets, "Import Styles…");
    ui.separator();
    items(app, ui, &[C::CopyStyle, C::PasteStyle, C::ClearStyle]);
    ui.separator();
    item(app, ui, C::LayerStyle);
}

pub fn shapes(app: &mut PhotogonApp, ui: &mut Ui) {
    item(app, ui, C::DefineCustomShape);
    let mine = shape_panel::mine(app);
    if entry(ui, mine.is_some(), "Delete Shape")
        && let Some(name) = mine
    {
        shape_panel::delete(app, &name);
    }
    named(app, ui, C::ImportPresets, "Import Shapes…");
}

pub fn tool_presets(app: &mut PhotogonApp, ui: &mut Ui) {
    gutter(ui);
    let tool = app.tools.current;
    let has_settings = !presets::fields(tool).is_empty();
    if entry(ui, has_settings, "New Tool Preset…") {
        let name = String::new();
        app.dialog = Some(Dialog::SaveToolPreset(SaveToolPreset { tool, name }));
    }
    let chosen = crate::panels::tool_presets::chosen(app);
    if entry(ui, chosen.is_some(), "Delete Tool Preset")
        && let Some(gone) = chosen
    {
        crate::panels::tool_presets::delete(app, gone);
    }
    ui.separator();
    if entry(ui, has_settings, "Reset Tool") {
        presets::apply(&presets::factory(tool), &mut app.tools.options);
        app.status = format!("The {} tool has its factory settings.", tool.label());
    }
    ui.separator();
    let all = app.settings.panels.all_tool_presets;
    if tick(ui, all, "Show All Tool Presets") {
        app.settings.panels.all_tool_presets = true;
    }
    if tick(ui, !all, "Show Current Tool Presets") {
        app.settings.panels.all_tool_presets = false;
    }
}
