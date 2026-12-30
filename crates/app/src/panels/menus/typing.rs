//! Menus of the Character and Paragraph panels.

use egui::Ui;
use photogon_core::doc::{Caps, CharStyle, ParaStyle, Script, TextAlign};

use super::{entry, tick};
use crate::app::PhotogonApp;
use crate::commands::Command as C;
use crate::menus::{gutter, items};
use crate::tools::text_format::{self, Change};

pub fn character(app: &mut PhotogonApp, ui: &mut Ui) {
    gutter(ui);
    let shown = text_format::shown_or_next(app);
    let s = &shown.style;
    let mut out = CharStyle::default();
    let caps = s.caps.unwrap_or(Caps::Normal);
    let script = s.script.unwrap_or(Script::Normal);
    for (kind, name) in [(Caps::All, "All Caps"), (Caps::Small, "Small Caps")] {
        if tick(ui, caps == kind, name) {
            out.caps = Some(if caps == kind { Caps::Normal } else { kind });
        }
    }
    for (kind, name) in [(Script::Super, "Superscript"), (Script::Sub, "Subscript")] {
        if tick(ui, script == kind, name) {
            let next = if script == kind { Script::Normal } else { kind };
            out.script = Some(next);
        }
    }
    ui.separator();
    let (underline, strike) = (s.underline.unwrap_or(false), s.strike.unwrap_or(false));
    if tick(ui, underline, "Underline") {
        out.underline = Some(!underline);
    }
    if tick(ui, strike, "Strikethrough") {
        out.strike = Some(!strike);
    }
    ui.separator();
    if entry(ui, true, "Reset Character") {
        out = CharStyle {
            kerning: Some(0.0),
            baseline: Some(0.0),
            h_scale: Some(1.0),
            v_scale: Some(1.0),
            caps: Some(Caps::Normal),
            script: Some(Script::Normal),
            underline: Some(false),
            strike: Some(false),
            ..CharStyle::default()
        };
    }
    if out != CharStyle::default() {
        let change = Change {
            chars: out,
            ..Change::default()
        };
        text_format::apply(app, shown.id, &change);
    }
}

pub fn paragraph(app: &mut PhotogonApp, ui: &mut Ui) {
    let shown = text_format::shown_or_next(app);
    items(app, ui, &[C::TextToParagraph, C::TextToPoint]);
    ui.separator();
    if entry(ui, true, "Reset Paragraph") {
        text_format::paragraph(app, shown.id, |p| *p = ParaStyle::default());
        text_format::align(app, shown.id, TextAlign::Left);
    }
}
