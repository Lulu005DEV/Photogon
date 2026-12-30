//! The Glyphs panel: every character of the font, drawn in the font, for
//! putting into the text being typed.

use std::collections::HashMap;
use std::sync::Arc;

use egui::{
    Button, ColorImage, ComboBox, Id, Image, ScrollArea, TextureHandle, TextureOptions, Ui, vec2,
};
use photogon_core::text::BLOCKS;

use crate::app::PhotogonApp;
use crate::fonts::Fonts;
use crate::tools::{insert_text, text_format};

const COLUMNS: usize = 8;
const CELL: f32 = 30.0;
const GLYPH_SIZE: f32 = 20.0;

#[derive(Clone, Default)]
struct Cache {
    covered: HashMap<String, Arc<Vec<char>>>,
    pictures: HashMap<(String, char, bool), Option<TextureHandle>>,
}

fn cache_id() -> Id {
    Id::NULL.with("glyph-cache")
}

fn covered(ui: &Ui, fonts: &Fonts, family: &str) -> Arc<Vec<char>> {
    let hit = ui.data(|d| {
        d.get_temp::<Cache>(cache_id())
            .and_then(|c| c.covered.get(family).cloned())
    });
    if let Some(list) = hit {
        return list;
    }
    let list = Arc::new(fonts.library().covered(family));
    ui.data_mut(|d| {
        d.get_temp_mut_or_default::<Cache>(cache_id())
            .covered
            .insert(family.to_owned(), list.clone());
    });
    list
}

fn picture(ui: &Ui, fonts: &Fonts, family: &str, c: char) -> Option<TextureHandle> {
    let dark = ui.visuals().dark_mode;
    let key = (family.to_owned(), c, dark);
    if let Some(hit) = ui.data(|d| {
        d.get_temp::<Cache>(cache_id())
            .and_then(|cache| cache.pictures.get(&key).cloned())
    }) {
        return hit;
    }
    let ppp = ui.ctx().pixels_per_point();
    let col = ui.visuals().text_color();
    let sample = fonts.library().sample(
        family,
        &c.to_string(),
        GLYPH_SIZE * ppp,
        [col.r(), col.g(), col.b(), 255],
    );
    let texture = sample.map(|s| {
        ui.ctx().load_texture(
            format!("glyph-{}-{}", c as u32, dark),
            ColorImage::from_rgba_unmultiplied([s.width, s.height], &s.rgba),
            TextureOptions::LINEAR,
        )
    });
    ui.data_mut(|d| {
        d.get_temp_mut_or_default::<Cache>(cache_id())
            .pictures
            .insert(key, texture.clone());
    });
    texture
}

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let shown = text_format::shown_or_next(app);
    let typing = app.tools.text.is_some();
    let family = shown.style.family.clone().unwrap_or_default();
    let fonts = app.fonts.clone();
    let list = covered(ui, &fonts, &family);
    let block_id = Id::NULL.with("glyph-block");
    let mut block: usize = ui.data(|d| d.get_temp(block_id)).unwrap_or(0);
    ComboBox::from_id_salt("glyph-block")
        .selected_text(BLOCKS[block.min(BLOCKS.len() - 1)].name)
        .show_ui(ui, |ui| {
            for (i, b) in BLOCKS.iter().enumerate() {
                if !b.pick(&list).is_empty() {
                    ui.selectable_value(&mut block, i, b.name);
                }
            }
        });
    ui.data_mut(|d| d.insert_temp(block_id, block));
    let glyphs = BLOCKS[block.min(BLOCKS.len() - 1)].pick(&list);
    if glyphs.is_empty() {
        ui.weak("This font has no characters in this group.");
        return;
    }
    if !typing {
        ui.weak("Start typing with a Type tool, then click a glyph to insert it.");
    }
    let rows = glyphs.len().div_ceil(COLUMNS);
    let mut chosen = None;
    ScrollArea::vertical()
        .id_salt("glyph-grid")
        .max_height(CELL * 5.0)
        .show_rows(ui, CELL, rows, |ui, range| {
            for row in range {
                ui.horizontal(|ui| {
                    for &c in glyphs.iter().skip(row * COLUMNS).take(COLUMNS) {
                        let hint = format!("{c}  U+{:04X}", u32::from(c));
                        let size = vec2(CELL - 4.0, CELL - 4.0);
                        let response = match picture(ui, &fonts, &family, c) {
                            Some(t) => {
                                let ppp = ui.ctx().pixels_per_point();
                                let natural = t.resolution_vec2() / ppp;
                                let fit = (size.x / natural.x).min(size.y / natural.y).min(1.0);
                                let image =
                                    Image::new((t.id(), natural * fit)).alt_text(hint.clone());
                                ui.add_sized(size, Button::image(image))
                            }
                            None => ui.add_sized(size, Button::new("")),
                        };
                        if response.on_hover_text(hint).clicked() {
                            chosen = Some(c);
                        }
                    }
                });
            }
        });
    if let (Some(c), true) = (chosen, typing) {
        insert_text(app, &c.to_string());
    }
}
