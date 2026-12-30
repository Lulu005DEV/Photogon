//! The Tools, Cursors, Transparency & Gamut, Units & Rulers, Guides, Grid &
//! Slices and Type pages.

use egui::{ComboBox, TextEdit, Ui};
use photogon_core::units::Unit;

use super::rows::{choice, color, number, switch};
use crate::app::PhotogonApp;
use crate::dialogs::{Dialog, ToolKeys};
use crate::settings::typing::Placeholder;
use crate::settings::view::{CHECKER_COLORS, CheckerSize, FontPreview, PaintCursor};

pub fn tools(app: &mut PhotogonApp, ui: &mut Ui) {
    switch(
        ui,
        &mut app.settings.look.hover_groups,
        "Show Tool Groups on Hover",
        "The tools that share a button open when the pointer rests on it. Off: hold the button \
         down, or click the small triangle in its corner. A right click always opens them.",
    );
    let v = &mut app.settings.view;
    switch(
        ui,
        &mut v.wheel_zooms,
        "Zoom with Scroll Wheel",
        "Off: the wheel scrolls the picture and Alt with the wheel zooms.",
    );
    switch(
        ui,
        &mut v.animated_zoom,
        "Animated Zoom",
        "Zoom In, Zoom Out, 100% and clicks with the Zoom tool glide to the new size.",
    );
    switch(
        ui,
        &mut v.overscroll,
        "Overscroll",
        "The picture can be moved past the edges of the window. Off: a picture that fits stays in \
         the middle.",
    );
    switch(
        ui,
        &mut v.pen_lean,
        "Use Windows Ink for the Pen",
        "Reads how a pen leans and is turned, its wheel and its eraser end. Untested on a real \
         tablet: switch it off if the pen does not paint as it should.",
    );
    ui.add_space(8.0);
    if ui.button("Tool Keys…").clicked() {
        app.dialog = Some(Dialog::ToolKeys(ToolKeys::default()));
    }
    ui.weak("Extra keys for tools. Opening it keeps the changes made here.");
}

pub fn cursors(app: &mut PhotogonApp, ui: &mut Ui) {
    switch(
        ui,
        &mut app.settings.tool_cursors,
        "Draw a cursor for each tool",
        "Off: the system's own pointer is used over the picture.",
    );
    ui.add_enabled_ui(app.settings.tool_cursors, |ui| {
        let v = &mut app.settings.view;
        ui.add_space(6.0);
        ui.strong("Painting Cursors");
        for (value, name) in [
            (PaintCursor::Standard, "Standard: the tool's icon"),
            (PaintCursor::Precise, "Precise: a crosshair"),
            (
                PaintCursor::BrushTip,
                "Brush Tip: a ring the size of the brush",
            ),
        ] {
            ui.radio_value(&mut v.paint_cursor, value, name);
        }
        ui.add_enabled_ui(v.paint_cursor == PaintCursor::BrushTip, |ui| {
            ui.checkbox(&mut v.crosshair_in_tip, "Show the middle of the brush");
        });
        ui.add_space(6.0);
        ui.strong("Other Cursors");
        ui.radio_value(
            &mut v.precise_cursor,
            false,
            "Standard: with the tool's icon",
        );
        ui.radio_value(&mut v.precise_cursor, true, "Precise: just the crosshair");
    });
}

pub fn transparency(app: &mut PhotogonApp, ui: &mut Ui) {
    let v = &mut app.settings.view;
    ui.strong("Transparency");
    choice(ui, "Grid Size", &mut v.checker_size, &CheckerSize::ALL);
    ui.horizontal(|ui| {
        let label = ui.label("Grid Colors");
        let named = CHECKER_COLORS.iter().find(|c| c.1 == v.checker_colors);
        ComboBox::from_id_salt("checker-colors")
            .selected_text(named.map_or("Custom", |c| c.0))
            .show_ui(ui, |ui| {
                for (name, colors) in CHECKER_COLORS {
                    ui.selectable_value(&mut v.checker_colors, colors, name);
                }
            })
            .response
            .labelled_by(label.id);
    });
    color(ui, "First color", &mut v.checker_colors[0]);
    color(ui, "Second color", &mut v.checker_colors[1]);
    ui.add_space(8.0);
    ui.strong("Gamut Warning");
    color(ui, "Warning color", &mut v.gamut_mark);
    ui.weak(
        "Painted over colors that the proof device cannot print, while View > Gamut Warning is on.",
    );
}

pub fn units(app: &mut PhotogonApp, ui: &mut Ui) {
    let units = Unit::ALL.map(|u| (u, u.label()));
    choice(
        ui,
        "Ruler units",
        &mut app.settings.guides.ruler_unit,
        &units,
    );
    ui.weak("Also the units of the Info panel.");
    ui.add_space(6.0);
    choice(
        ui,
        "Units in size dialogs",
        &mut app.settings.view.dialog_unit,
        &units,
    );
    ui.weak("What New, Image Size and Canvas Size start with.");
    ui.add_space(6.0);
    let units = [Unit::Pixels, Unit::Points, Unit::Millimetres].map(|u| (u, u.label()));
    choice(ui, "Type", &mut app.settings.view.type_unit, &units);
    ui.weak("Font sizes, line spacing and baseline shift.");
}

pub fn guides(app: &mut PhotogonApp, ui: &mut Ui) {
    ui.strong("Guides");
    color(ui, "Guide color", &mut app.settings.view.guide_color);
    ui.checkbox(
        &mut app.settings.guides.smart_guides,
        "Smart Guides (basic)",
    );
    ui.add_space(8.0);
    ui.strong("Grid");
    color(ui, "Grid color", &mut app.settings.view.grid_color);
    let grid = &mut app.settings.guides.grid;
    number(ui, "Gridline every", &mut grid.spacing, 2.0..=4096.0, " px");
    number(ui, "Subdivisions", &mut grid.subdivisions, 1..=32, "");
    ui.add_space(8.0);
    ui.strong("Slices");
    color(ui, "Slice color", &mut app.settings.view.slice_color);
}

pub fn typing(app: &mut PhotogonApp, ui: &mut Ui) {
    let v = &mut app.settings.view;
    switch(
        ui,
        &mut v.smart_quotes,
        "Use Smart Quotes",
        "Straight quotes turn into curly ones as you type on the picture.",
    );
    ui.add_space(6.0);
    choice(
        ui,
        "Font preview size",
        &mut v.font_preview,
        &FontPreview::ALL,
    );
    ui.weak("How big font names are drawn in the font lists.");
    ui.add_space(10.0);
    placeholder(app, ui);
}

/// The words new text layers start with. An emptied field goes back to the
/// standard ones, which it shows in gray meanwhile.
fn placeholder(app: &mut PhotogonApp, ui: &mut Ui) {
    let p = &mut app.settings.placeholder;
    ui.strong("Placeholder text");
    switch(
        ui,
        &mut p.fill,
        "Fill new type layers with placeholder text",
        "It is selected, so typing replaces it.",
    );
    let [point, area] = Placeholder::STANDARD;
    for (name, text, standard, rows) in [
        ("For text started with a click", &mut p.point, point, 1),
        ("For text in a box", &mut p.area, area, 4),
    ] {
        let label = ui.label(name);
        ui.add(
            TextEdit::multiline(text)
                .hint_text(standard)
                .desired_rows(rows)
                .desired_width(f32::INFINITY),
        )
        .labelled_by(label.id);
    }
    ui.weak("Emptying a field brings back the standard text.");
}
