//! Character and paragraph styles: saved settings applied with a click.

use egui::Ui;
use photogon_core::doc::CharStyle;

use crate::app::PhotogonApp;
use crate::tools::text_format::{self, Change};

/// The settings worth saving: what is in force at the caret, without the
/// values that are only the defaults.
fn current_style(shown: &text_format::Shown) -> CharStyle {
    let mut s = shown.style.clone();
    // Zero and one are the defaults; saving them would only add noise.
    if s.kerning == Some(0.0) {
        s.kerning = None;
    }
    if s.baseline == Some(0.0) {
        s.baseline = None;
    }
    if s.h_scale == Some(1.0) {
        s.h_scale = None;
    }
    if s.v_scale == Some(1.0) {
        s.v_scale = None;
    }
    if s.underline == Some(false) {
        s.underline = None;
    }
    if s.strike == Some(false) {
        s.strike = None;
    }
    s
}

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let shown = text_format::shown_or_next(app);
    ui.horizontal(|ui| {
        let label = ui.label("Name");
        ui.text_edit_singleline(&mut app.type_styles.name)
            .labelled_by(label.id);
    });
    ui.horizontal_wrapped(|ui| {
        if ui
            .button("Save character style")
            .on_hover_text("Saves the character settings at the caret")
            .clicked()
        {
            let note = app.type_styles.add_character(current_style(&shown));
            app.status = note.unwrap_or_default();
        }
        if ui
            .button("Save paragraph style")
            .on_hover_text("Saves the alignment, indents and spacing of this paragraph")
            .clicked()
        {
            let p = shown.spec.para_style(shown.paragraph);
            let note = app
                .type_styles
                .add_paragraph(p, p.align.or(Some(shown.spec.align)));
            app.status = note.unwrap_or_default();
        }
    });
    ui.weak("Styles are copied onto the text when applied (basic): changing a style later does not update text that used it.");
    ui.separator();
    ui.strong("Character styles");
    let mut remove = None;
    let mut apply = None;
    for (i, p) in app.type_styles.characters.iter().enumerate() {
        ui.horizontal(|ui| {
            if ui
                .button(&p.name)
                .on_hover_text("Apply to the selection")
                .clicked()
            {
                apply = Some(p.style.clone());
            }
            if ui
                .small_button("Delete")
                .on_hover_text("Delete this style")
                .clicked()
            {
                remove = Some(i);
            }
        });
    }
    if app.type_styles.characters.is_empty() {
        ui.weak("None saved yet.");
    }
    if let Some(style) = apply {
        text_format::apply(
            app,
            shown.id,
            &Change {
                chars: style,
                ..Change::default()
            },
        );
    }
    if let Some(i) = remove {
        app.type_styles.characters.remove(i);
        app.status = app.type_styles.write().unwrap_or_default();
    }
    ui.separator();
    ui.strong("Paragraph styles");
    let mut remove = None;
    let mut apply = None;
    for (i, p) in app.type_styles.paragraphs.iter().enumerate() {
        ui.horizontal(|ui| {
            if ui
                .button(&p.name)
                .on_hover_text("Apply to the paragraph")
                .clicked()
            {
                apply = Some(p.clone());
            }
            if ui
                .small_button("Delete")
                .on_hover_text("Delete this style")
                .clicked()
            {
                remove = Some(i);
            }
        });
    }
    if app.type_styles.paragraphs.is_empty() {
        ui.weak("None saved yet.");
    }
    if let Some(preset) = apply {
        let style = preset.style;
        text_format::paragraph(app, shown.id, move |q| *q = style);
        if let Some(a) = preset.align {
            text_format::align(app, shown.id, a);
        }
    }
    if let Some(i) = remove {
        app.type_styles.paragraphs.remove(i);
        app.status = app.type_styles.write().unwrap_or_default();
    }
}
