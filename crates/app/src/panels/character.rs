//! The Character panel: font, size, spacing, scaling, caps, scripts,
//! OpenType features, language and edge smoothing for the chosen characters.

use egui::{ComboBox, DragValue, Grid, RichText, Ui};
use photogon_core::doc::{AutoKern, Caps, CharStyle, Script};

use super::text_features;
use super::type_fields::{Measure, font, smoothing};
use crate::app::PhotogonApp;
use crate::color_picker::color_box;
use crate::tools::text_format::{self, Change, Shown};

/// A drag box that reports a new value only when it was changed.
fn number(
    ui: &mut Ui,
    label: &str,
    hint: &str,
    value: f32,
    range: std::ops::RangeInclusive<f32>,
    suffix: &str,
) -> Option<f32> {
    let mut v = value;
    let name = ui.label(label).on_hover_text(hint);
    let r = ui
        .add(
            DragValue::new(&mut v)
                .range(range)
                .max_decimals(2)
                .speed(0.5)
                .suffix(suffix),
        )
        .labelled_by(name.id)
        .on_hover_text(hint);
    r.changed().then_some(v)
}

/// A toggle button that reports the new state only when it was clicked.
fn flag(ui: &mut Ui, face: RichText, name: &str, hint: &str, on: bool) -> Option<bool> {
    let mut v = on;
    let enabled = ui.is_enabled();
    let r = ui.toggle_value(&mut v, face);
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, on, name));
    r.on_hover_text(hint).changed().then_some(v)
}

/// Numbers offered in the Kerning menu, in thousandths of an em.
const KERNS: [i32; 13] = [-100, -75, -50, -25, -10, -5, 0, 5, 10, 25, 50, 75, 100];

/// Metrics, Optical or a number of one's own.
fn kerning(ui: &mut Ui, s: &CharStyle, out: &mut CharStyle) {
    let tip = "Metrics uses the spacing in the font, Optical (basic) the shapes of the letters. \
               A number is the space before the first chosen letter, in thousandths of an em.";
    let kind = s.auto_kern.unwrap_or_default();
    let own = s.kerning.unwrap_or(0.0);
    let name = ui.label("Kerning").on_hover_text(tip);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        let shown = match kind {
            AutoKern::Metrics => "Metrics",
            AutoKern::Optical => "Optical",
            AutoKern::Off => "Number",
        };
        ComboBox::from_id_salt("kerning")
            .selected_text(shown)
            .width(66.0)
            .show_ui(ui, |ui| {
                for (value, name) in [
                    (AutoKern::Metrics, "Metrics"),
                    (AutoKern::Optical, "Optical (basic)"),
                ] {
                    if ui.selectable_label(kind == value, name).clicked() {
                        (out.auto_kern, out.kerning) = (Some(value), Some(0.0));
                    }
                }
                ui.separator();
                for n in KERNS {
                    let on = kind == AutoKern::Off && own == n as f32;
                    if ui.selectable_label(on, n.to_string()).clicked() {
                        (out.auto_kern, out.kerning) = (Some(AutoKern::Off), Some(n as f32));
                    }
                }
            })
            .response
            .labelled_by(name.id)
            .on_hover_text(tip);
        if kind == AutoKern::Off || own != 0.0 {
            let mut v = own;
            let drag = DragValue::new(&mut v).range(-1000.0..=1000.0).speed(1.0);
            if ui.add(drag).on_hover_text("Kerning amount").changed() {
                (out.auto_kern, out.kerning) = (Some(AutoKern::Off), Some(v));
            }
        }
    });
}

fn spacing(ui: &mut Ui, shown: &Shown, m: Measure, view: &mut f32, out: &mut CharStyle) {
    let s = &shown.style;
    let size = "Font size";
    if let Some(v) = m.field(ui, "Size", size, *view, 0.5..=4000.0, false) {
        *view = v;
    }
    let tip = "Space from the line above. Type auto, or 0, for automatic; the Paragraph panel \
               says how much that is.";
    let leading = s.leading.unwrap_or(0.0);
    if let Some(v) = m.field(ui, "Leading", tip, leading, 0.0..=5000.0, true) {
        out.leading = Some(v);
    }
    ui.end_row();
    kerning(ui, s, out);
    let tip = "Space after every chosen letter, in thousandths of an em";
    let tracking = s.tracking.unwrap_or(0.0);
    if let Some(v) = number(ui, "Tracking", tip, tracking, -200.0..=1000.0, "") {
        out.tracking = Some(v);
    }
    ui.end_row();
    let tall = s.v_scale.unwrap_or(1.0) * 100.0;
    if let Some(v) = number(ui, "Height", "Vertical scale", tall, 10.0..=1000.0, " %") {
        out.v_scale = Some(v / 100.0);
    }
    let wide = s.h_scale.unwrap_or(1.0) * 100.0;
    if let Some(v) = number(ui, "Width", "Horizontal scale", wide, 10.0..=1000.0, " %") {
        out.h_scale = Some(v / 100.0);
    }
    ui.end_row();
    let tip = "Baseline shift: raises the letters, or lowers them when negative";
    let shift = s.baseline.unwrap_or(0.0);
    if let Some(v) = m.field(ui, "Shift", tip, shift, -2000.0..=2000.0, false) {
        out.baseline = Some(v);
    }
}

fn decorations(ui: &mut Ui, s: &CharStyle, out: &mut CharStyle) {
    let caps = s.caps.unwrap_or(Caps::Normal);
    let script = s.script.unwrap_or(Script::Normal);
    let plain = |t: &str| RichText::new(t);
    let on = |v: Option<bool>| v.unwrap_or(false);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let tip = "Faux Bold: the font's own bold if it has one, otherwise thickened letters";
        let face = plain("T").strong();
        out.bold = flag(ui, face, "Faux Bold", tip, on(s.bold)).or(out.bold);
        let tip = "Faux Italic: the font's own italic if it has one, otherwise slanted letters";
        let face = plain("T").italics();
        out.italic = flag(ui, face, "Faux Italic", tip, on(s.italic)).or(out.italic);
        if let Some(v) = flag(ui, plain("TT"), "TT", "All caps", caps == Caps::All) {
            out.caps = Some(if v { Caps::All } else { Caps::Normal });
        }
        if let Some(v) = flag(ui, plain("Tt"), "Tt", "Small caps", caps == Caps::Small) {
            out.caps = Some(if v { Caps::Small } else { Caps::Normal });
        }
        let up = "T\u{00B9}";
        if let Some(v) = flag(ui, plain(up), up, "Superscript", script == Script::Super) {
            out.script = Some(if v { Script::Super } else { Script::Normal });
        }
        let down = "T\u{2081}";
        if let Some(v) = flag(ui, plain(down), down, "Subscript", script == Script::Sub) {
            out.script = Some(if v { Script::Sub } else { Script::Normal });
        }
        let face = plain("T").underline();
        out.underline = flag(ui, face, "U", "Underline", on(s.underline)).or(out.underline);
        let face = plain("T").strikethrough();
        out.strike = flag(ui, face, "S", "Strikethrough", on(s.strike)).or(out.strike);
    });
}

fn language(ui: &mut Ui, none: &mut bool) {
    let names = [(false, "English: USA"), (true, "None")];
    let now = names.iter().find(|n| n.0 == *none).map_or("", |n| n.1);
    let tip = "The language Check Spelling reads this layer in. None leaves the layer out.";
    ComboBox::from_id_salt("language")
        .selected_text(now)
        .width(104.0)
        .show_ui(ui, |ui| {
            for (value, name) in names {
                ui.selectable_value(none, value, name);
            }
        })
        .response
        .on_hover_text(tip);
}

fn body(app: &PhotogonApp, ui: &mut Ui, shown: &Shown) -> Change {
    let fonts = app.fonts.clone();
    let mut view = shown.view.clone();
    ui.horizontal_wrapped(|ui| font(ui, "panel", &mut view, &fonts));
    let mut own = CharStyle::default();
    Grid::new("character-grid").num_columns(4).show(ui, |ui| {
        spacing(ui, shown, Measure::of(app), &mut view.size, &mut own);
        ui.label("Color");
        color_box(ui, "Text color", &mut view.color);
        ui.end_row();
    });
    decorations(ui, &shown.style, &mut own);
    if let Some(features) = text_features::show(ui, &shown.style) {
        own.features = Some(features);
    }
    ui.horizontal(|ui| {
        language(ui, &mut view.no_language);
        smoothing(ui, "panel", &mut view.anti_alias);
    });
    let mut change = Change::between(&shown.view, &view);
    change.chars.merge(&own);
    change
}

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let shown = text_format::shown_or_next(app);
    let change = body(app, ui, &shown);
    if !change.is_empty() {
        change.remember(&mut app.tools.options);
    }
    text_format::apply(app, shown.id, &change);
}
