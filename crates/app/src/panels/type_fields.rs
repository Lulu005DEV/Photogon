//! Fields shared by everything that edits text: sizes in the unit chosen in
//! Preferences, the font style menu, alignment and edge smoothing.

use egui::{ComboBox, DragValue, Ui};
use photogon_core::doc::{AntiAlias, TextAlign, TextSpec};
use photogon_core::text::names;
use photogon_core::units::Unit;

use crate::app::PhotogonApp;
use crate::icons::{prim_button, typing};

/// How lengths of text are shown.
#[derive(Clone, Copy)]
pub struct Measure {
    pub unit: Unit,
    pub dpi: f64,
}

/// Sizes in the drop-down beside the field.
const SIZES: [f64; 15] = [
    6.0, 8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 18.0, 24.0, 30.0, 36.0, 48.0, 60.0, 72.0, 96.0,
];

impl Measure {
    pub fn of(app: &PhotogonApp) -> Self {
        Self {
            unit: app.settings.view.type_unit,
            dpi: app.tab().map_or(72.0, |t| f64::from(t.doc.info.dpi)),
        }
    }

    fn per_pixel(self) -> f64 {
        self.unit.per_pixel(self.dpi)
    }

    /// What was typed, in the shown unit. A unit after the number wins.
    fn parse(self, text: &str) -> Option<f64> {
        let text = text.trim().to_lowercase();
        if text.starts_with("(auto") || text.starts_with("auto") {
            return Some(0.0);
        }
        let split = text
            .find(|c: char| c.is_alphabetic() || c == '"')
            .unwrap_or(text.len());
        let value: f64 = text[..split].trim().replace(',', ".").parse().ok()?;
        let named = text[split..].trim();
        let unit = Unit::ALL.into_iter().find(|u| u.short() == named);
        let unit = unit.unwrap_or(self.unit);
        Some(value / unit.per_pixel(self.dpi) * self.per_pixel())
    }

    /// A field for a length in pixels; the new length when it was changed.
    /// With `auto`, 0 reads "(Auto)".
    pub fn field(
        self,
        ui: &mut Ui,
        name: &str,
        hint: &str,
        px: f32,
        range: std::ops::RangeInclusive<f32>,
        auto: bool,
    ) -> Option<f32> {
        let per = self.per_pixel();
        let mut shown = f64::from(px) * per;
        let is_auto = auto && px == 0.0;
        let label = ui.label(name).on_hover_text(hint);
        let suffix = if is_auto {
            String::new()
        } else {
            format!(" {}", self.unit.short())
        };
        let drag = DragValue::new(&mut shown)
            .range(f64::from(*range.start()) * per..=f64::from(*range.end()) * per)
            .speed(0.25)
            .max_decimals(2)
            .suffix(suffix)
            .custom_formatter(move |v, decimals| {
                if auto && v == 0.0 {
                    return "(Auto)".to_owned();
                }
                egui::emath::format_with_decimals_in_range(v, decimals)
            })
            .custom_parser(move |s| self.parse(s));
        let r = ui.add(drag).labelled_by(label.id).on_hover_text(hint);
        r.changed().then(|| (shown / per) as f32)
    }

    /// The size field with common sizes in a menu beside it.
    pub fn size(self, ui: &mut Ui, id: &str, px: &mut f32) {
        if let Some(v) = self.field(ui, "Size", "Font size", *px, 0.5..=4000.0, false) {
            *px = v;
        }
        ui.spacing_mut().item_spacing.x -= 5.0;
        ComboBox::from_id_salt(("sizes", id))
            .selected_text("")
            .width(20.0)
            .show_ui(ui, |ui| {
                ui.set_min_width(70.0);
                for v in SIZES {
                    let text = format!("{v} {}", self.unit.short());
                    let own = v / self.per_pixel();
                    let on = (f64::from(*px) - own).abs() < 0.01;
                    if ui.selectable_label(on, text).clicked() {
                        *px = own as f32;
                    }
                }
            })
            .response
            .on_hover_text("Common sizes");
        ui.spacing_mut().item_spacing.x += 5.0;
    }
}

/// The font menu and the menu of the styles it has.
pub fn font(ui: &mut Ui, id: &str, spec: &mut TextSpec, fonts: &crate::fonts::Fonts) {
    let before = spec.family.clone();
    super::font_picker::show(ui, id, &mut spec.family, fonts);
    let styles = names::styles(&spec.family);
    if spec.family != before && !styles.contains(&spec.face) {
        spec.face.clear();
    }
    let now = names::face(&spec.family, &spec.face, spec.bold, spec.italic);
    let shown = now.map_or_else(|| "Regular".to_owned(), |c| c.face.style);
    ComboBox::from_id_salt(("font-style", id))
        .selected_text(&shown)
        .width(96.0)
        .height(480.0)
        .show_ui(ui, |ui| {
            for name in &styles {
                if ui.selectable_label(*name == shown, name).clicked() {
                    spec.face.clone_from(name);
                    (spec.bold, spec.italic) = (false, false);
                }
            }
        })
        .response
        .on_hover_text("Font style");
}

/// Left, center and right, as icons.
pub fn alignment(ui: &mut Ui, align: &mut TextAlign) {
    for (to, picture, name) in [
        (TextAlign::Left, typing::LEFT, "Left"),
        (TextAlign::Center, typing::CENTER, "Center"),
        (TextAlign::Right, typing::RIGHT, "Right"),
    ] {
        if prim_button(ui, picture, name, *align == to, 24.0).clicked() {
            *align = to;
        }
    }
}

pub fn smoothing(ui: &mut Ui, id: &str, mode: &mut AntiAlias) {
    let now = AntiAlias::ALL.iter().find(|m| m.0 == *mode);
    ComboBox::from_id_salt(("anti-alias", id))
        .selected_text(now.map_or("", |m| m.1))
        .width(70.0)
        .show_ui(ui, |ui| {
            for (value, name) in AntiAlias::ALL {
                ui.selectable_value(mode, value, name);
            }
        })
        .response
        .on_hover_text("Anti-aliasing: how the edges of the letters are smoothed");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_sizes_may_name_their_unit() {
        let m = Measure {
            unit: Unit::Points,
            dpi: 144.0,
        };
        assert_eq!(m.parse("12"), Some(12.0));
        assert_eq!(m.parse(" 12 pt"), Some(12.0));
        assert_eq!(m.parse("48px"), Some(24.0));
        assert_eq!(m.parse("(Auto)"), Some(0.0));
        assert_eq!(m.parse("1,5"), Some(1.5));
        assert!((m.parse("25.4 mm").unwrap_or(0.0) - 72.0).abs() < 1e-9);
        assert_eq!(m.parse("big"), None);
    }
}
