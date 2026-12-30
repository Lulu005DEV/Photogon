//! The Filter Gallery's list: every effect shown on a piece of the picture.

use std::sync::Arc;

use egui::{CollapsingHeader, ColorImage, TextureHandle, TextureOptions, Ui};
use photogon_core::filter::fx::Group;
use photogon_core::filter::{self, Filter};
use photogon_core::{Document, IRect, Layer};

use super::gallery::Gallery;
use crate::canvas::on_screen::Colors;
use crate::widgets::picture_tile;

/// The groups of Photoshop's gallery, then those of other filters that can be
/// stacked here as well.
const GROUPS: [Group; 12] = [
    Group::Artistic,
    Group::Strokes,
    Group::Distort,
    Group::Sketch,
    Group::Stylise,
    Group::Texture,
    Group::Blur,
    Group::Sharpen,
    Group::Noise,
    Group::Pixelate,
    Group::Render,
    Group::Other,
];

const THUMB: (i32, i32) = (72, 54);

fn group_of(filter: &Filter) -> Group {
    match filter {
        Filter::Fx(fx) => fx.kind.spec().group,
        Filter::GaussianBlur { .. } | Filter::BoxBlur { .. } | Filter::MotionBlur { .. } => {
            Group::Blur
        }
        Filter::Sharpen { .. } | Filter::UnsharpMask { .. } => Group::Sharpen,
        Filter::AddNoise { .. } | Filter::Median { .. } => Group::Noise,
        Filter::Mosaic { .. } => Group::Pixelate,
        Filter::Emboss { .. } | Filter::FindEdges => Group::Stylise,
        Filter::HighPass { .. } | Filter::Vignette { .. } => Group::Other,
    }
}

/// The middle of the layer, reduced to the size of a thumbnail.
fn sample(doc: &Document) -> Option<Document> {
    let layer = doc.active_layer()?;
    let bounds = layer.pixel_bounds().intersect(doc.canvas());
    if bounds.is_empty() {
        return None;
    }
    let (w, h) = THUMB;
    let scale = (bounds.w as f32 / w as f32).min(bounds.h as f32 / h as f32);
    let (cx, cy) = (bounds.x + bounds.w / 2, bounds.y + bounds.h / 2);
    let mut small = Document::empty(w as u32, h as u32);
    let mut to = Layer::raster(small.allocate_id(), "Sample");
    let pixels: Vec<[f32; 4]> = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .map(|(x, y)| {
            let at = |v: i32, half: i32, c: i32| c + ((v - half) as f32 * scale) as i32;
            let spot = IRect::new(at(x, w / 2, cx), at(y, h / 2, cy), 1, 1);
            doc.layer_shown(layer, spot)[0]
        })
        .collect();
    to.write_canvas(IRect::new(0, 0, w, h), &pixels);
    let id = small.insert_top(to);
    small.active = Some(id);
    Some(small)
}

/// The effect on the sample, worked out once.
fn thumbnail(
    ui: &Ui,
    (sample, colors): (&Document, &Colors),
    name: &str,
    f: Filter,
    may: &mut bool,
) -> Option<TextureHandle> {
    let id = egui::Id::unique((
        "gallery-thumbnail",
        name,
        std::ptr::from_ref(sample) as usize,
    ));
    if let Some(made) = ui.data(|d| d.get_temp(id)) {
        return made;
    }
    // One in a frame, so that the window stays quick.
    if !std::mem::take(may) {
        ui.ctx().request_repaint();
        return None;
    }
    let mut doc = sample.clone();
    let layer = doc.active?;
    filter::apply_to_layer(&mut doc, layer, f);
    let (w, h) = THUMB;
    let mut px = doc.layer(layer)?.read_canvas(IRect::new(0, 0, w, h));
    colors.apply(&mut px);
    let bytes: Vec<u8> = px
        .iter()
        .flat_map(|p| {
            let clear = 0.8 * (1.0 - p[3]);
            [0, 1, 2].map(|c| ((p[c] * p[3] + clear).clamp(0.0, 1.0) * 255.0 + 0.5) as u8)
        })
        .collect();
    let image = ColorImage::from_rgb([w as usize, h as usize], &bytes);
    let texture = ui
        .ctx()
        .load_texture("gallery-thumbnail", image, TextureOptions::LINEAR);
    ui.data_mut(|d| d.insert_temp(id, Some(texture.clone())));
    Some(texture)
}

/// The effects by group, each shown on a piece of the picture. True when one
/// was picked.
pub fn list(ui: &mut Ui, g: &mut Gallery, base: Option<&Document>, colors: &Colors) -> bool {
    if g.sample.is_none() {
        g.sample = base.and_then(sample).map(Arc::new);
    }
    let (choices, small) = (g.choices.clone(), g.sample.clone());
    let current = g.items.get(g.selected).map(|e| e.name);
    let (mut picked, mut may) = (false, true);
    for group in GROUPS {
        let mut own: Vec<_> = choices.iter().filter(|c| group_of(&c.1) == group).collect();
        // Those that Photoshop's gallery has come before Photogon's own.
        own.sort_by_key(|c| !matches!(&c.1, Filter::Fx(fx) if fx.kind.spec().gallery));
        CollapsingHeader::new(group.name())
            .id_salt(("gallery-group", group.name()))
            .default_open(group == Group::Artistic)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for &&(name, filter) in &own {
                        let on = current == Some(name) && !g.adding;
                        let texture = small
                            .as_ref()
                            .and_then(|s| thumbnail(ui, (s, colors), name, filter, &mut may));
                        let texture = texture.as_ref();
                        if picture_tile(ui, THUMB, name, texture, on).clicked() {
                            g.pick(name, filter);
                            picked = true;
                        }
                    }
                });
            });
    }
    picked
}
