//! The right side of the style window: the buttons, and a swatch with the
//! style on it.

use egui::{TextureHandle, TextureOptions, Ui, vec2};
use photogon_core::doc::LayerEffects;
use photogon_core::fill::Pattern;

use crate::panels::styles;
use crate::settings::Settings;

/// The picture of the style as it stands.
#[derive(Default)]
pub struct Swatch(Option<(LayerEffects, TextureHandle)>);

impl Swatch {
    fn show(&mut self, ui: &mut Ui, fx: &LayerEffects, library: &[Pattern]) {
        if self.0.as_ref().is_none_or(|(made, _)| made != fx) {
            let image = styles::sample(fx, library.to_vec());
            let texture = ui
                .ctx()
                .load_texture("style-swatch", image, TextureOptions::LINEAR);
            self.0 = Some((fx.clone(), texture));
        }
        if let Some((_, texture)) = &self.0 {
            let picture = egui::Image::new((texture.id(), vec2(88.0, 88.0)));
            ui.add(picture).widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Image, true, "Sample of the style")
            });
        }
    }
}

/// OK, Cancel, New Style, Preview and the swatch. `Some` when the window
/// closes, with whether the style is kept.
pub fn show(
    ui: &mut Ui,
    made: &mut Option<String>,
    name: &mut String,
    preview: &mut bool,
    swatch: &mut Swatch,
    (fx, library): (&LayerEffects, &[Pattern]),
) -> Option<bool> {
    let wide = vec2(100.0, 24.0);
    let mut choice = None;
    ui.spacing_mut().item_spacing.y = 6.0;
    if ui.add_sized(wide, egui::Button::new("OK")).clicked() {
        choice = Some(true);
    }
    if ui.add_sized(wide, egui::Button::new("Cancel")).clicked() {
        choice = Some(false);
    }
    ui.add_enabled_ui(!fx.is_empty(), |ui| {
        let new = ui.add_sized(wide, egui::Button::new("New Style…"));
        egui::Popup::menu(&new)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_width(200.0);
                let label = ui.label("Name");
                let field = egui::TextEdit::singleline(name).desired_width(190.0);
                ui.add(field).labelled_by(label.id);
                let ok = !name.trim().is_empty();
                if ui
                    .add_enabled(ok, egui::Button::new("Add to My Styles"))
                    .clicked()
                {
                    *made = Some(name.trim().to_owned());
                    name.clear();
                    ui.close();
                }
            });
    });
    ui.checkbox(preview, "Preview")
        .on_hover_text("Shows the style on the picture");
    swatch.show(ui, fx, library);
    choice
}

/// Make Default and Reset to Default, for the effect on show.
pub fn defaults(ui: &mut Ui, settings: &mut Settings, fx: &mut LayerEffects, page: super::Page) {
    let super::Page::Effect(kind, i) = page else {
        return;
    };
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.add_space(70.0);
        if ui
            .button("Make Default")
            .on_hover_text("New effects of this kind start with these settings")
            .clicked()
        {
            let kept = &mut settings.effect_defaults;
            while kind.count(kept) > 0 {
                kind.remove(kept, 0);
            }
            kind.copy(fx, i, kept);
        }
        if ui.button("Reset to Default").clicked() {
            let mut start = LayerEffects::default();
            kind.add_as(&settings.effect_defaults, &mut start);
            kind.replace(fx, i, &start);
        }
    });
}
