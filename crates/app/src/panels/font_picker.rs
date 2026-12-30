//! A font list with a search box and each name drawn in its own face.

use std::collections::HashMap;

use egui::{
    ColorImage, ComboBox, Context, Id, ScrollArea, TextEdit, TextureHandle, TextureOptions, Ui,
    vec2,
};

use crate::fonts::Fonts;
use crate::settings::view::FontPreview;

/// The least height of a row.
const ROW: f32 = 26.0;

/// How big the previews are; kept in egui's memory because the picker is
/// drawn from places that do not have the settings at hand.
fn size_key() -> Id {
    Id::NULL.with("font-preview-size")
}

/// Takes the size chosen in Preferences.
pub fn set_preview(ctx: &Context, size: FontPreview) {
    ctx.data_mut(|d| d.insert_temp(size_key(), size));
}

fn shown_size(ui: &Ui) -> Option<f32> {
    let size = ui.data(|d| d.get_temp::<FontPreview>(size_key()));
    size.unwrap_or_default().points()
}

/// Pictures of font names, made when a row first comes into view.
#[derive(Clone, Default)]
struct Previews(HashMap<String, Option<TextureHandle>>);

fn preview(ui: &Ui, fonts: &Fonts, name: &str) -> Option<TextureHandle> {
    let dark = ui.visuals().dark_mode;
    let size = shown_size(ui)?;
    let key = format!("{name}\u{0}{dark}{size}");
    let id = Id::NULL.with("font-previews");
    let cached = ui.data(|d| {
        d.get_temp::<Previews>(id)
            .and_then(|p| p.0.get(&key).cloned())
    });
    if let Some(hit) = cached {
        return hit;
    }
    let ppp = ui.ctx().pixels_per_point();
    let c = ui.visuals().text_color();
    let sample = fonts
        .library()
        .sample(name, name, size * ppp, [c.r(), c.g(), c.b(), 255]);
    let texture = sample.map(|s| {
        ui.ctx().load_texture(
            format!("font-{key}"),
            ColorImage::from_rgba_unmultiplied([s.width, s.height], &s.rgba),
            TextureOptions::LINEAR,
        )
    });
    ui.data_mut(|d| {
        d.get_temp_mut_or_default::<Previews>(id)
            .0
            .insert(key, texture.clone());
    });
    texture
}

fn row(ui: &mut Ui, fonts: &Fonts, name: &str, family: &mut String, height: f32) {
    let on = family == name;
    ui.horizontal(|ui| {
        ui.allocate_ui(vec2(ui.available_width(), height - 4.0), |ui| {
            ui.horizontal_centered(|ui| {
                let mut picked = ui.selectable_label(on, name).clicked();
                if let Some(t) = preview(ui, fonts, name) {
                    let ppp = ui.ctx().pixels_per_point();
                    let size = t.resolution_vec2() / ppp;
                    let scale = (height - 6.0).min(size.y) / size.y.max(1.0);
                    let image =
                        egui::Image::new((t.id(), size * scale)).sense(egui::Sense::click());
                    picked |= ui.add(image).clicked();
                }
                if picked {
                    family.clone_from(&name.to_owned());
                    ui.close();
                }
            });
        });
    });
}

/// True on the first frame that the list is on screen.
fn just_opened(ui: &Ui, key: Id) -> bool {
    let key = key.with("frame");
    let now = ui.ctx().cumulative_frame_nr();
    let last: Option<u64> = ui.data(|d| d.get_temp(key));
    ui.data_mut(|d| d.insert_temp(key, now));
    last.is_none_or(|last| last + 1 < now)
}

/// The family chooser: a drop-down with a search box over the installed fonts.
pub fn show(ui: &mut Ui, id: &str, family: &mut String, fonts: &Fonts) {
    let shown = if family.is_empty() {
        fonts.standard()
    } else {
        family.as_str()
    };
    ComboBox::from_id_salt(("font", id))
        .selected_text(shown.to_owned())
        .width(150.0)
        .height(560.0)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show_ui(ui, |ui| {
            let key = Id::NULL.with(("font-search", id));
            let opened = just_opened(ui, key);
            let mut query: String = ui.data(|d| d.get_temp(key)).unwrap_or_default();
            if opened {
                query.clear();
            }
            let search = TextEdit::singleline(&mut query)
                .hint_text("Search fonts")
                .desired_width(240.0);
            let search = ui.add(search).on_hover_text("Search fonts");
            if opened {
                // Typing finds a font straight away.
                search.request_focus();
            }
            let chosen = search.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.data_mut(|d| d.insert_temp(key, query.clone()));
            let needle = query.to_lowercase();
            let names: Vec<&String> = fonts
                .families()
                .iter()
                .filter(|n| n.to_lowercase().contains(&needle))
                .collect();
            if names.is_empty() {
                ui.weak("No font matches.");
            }
            if chosen && let Some(first) = names.first() {
                family.clone_from(first);
                ui.close();
            }
            let height = shown_size(ui).map_or(ROW, |s| (s * 1.45).max(ROW));
            let mut list = ScrollArea::vertical().max_height(500.0);
            if opened && let Some(at) = names.iter().position(|n| *n == family) {
                let step = height + ui.spacing().item_spacing.y;
                list = list.vertical_scroll_offset((at as f32 - 3.0).max(0.0) * step);
            }
            list.show_rows(ui, height, names.len(), |ui, range| {
                for name in &names[range] {
                    row(ui, fonts, name, family, height);
                }
            });
        })
        .response
        .on_hover_text("Font");
}
