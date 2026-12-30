//! The small pictures of the Channels panel. They are made of a few hundred
//! pixels picked from the picture, and again only once a change is over.

use egui::{Color32, ColorImage, Rect, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui};
use photogon_core::composite::render_whole;
use photogon_core::doc::ChannelId;
use photogon_core::mode::{Plate, plate_values, plates_for};
use photogon_core::{Document, IRect};

use crate::app::PhotogonApp;
use crate::theme;

/// What a row of the panel stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    Picture,
    Plate(Plate),
    Saved(ChannelId),
}

/// The longer side in pixels.
const MOST: u32 = 40;

#[derive(Default)]
pub struct Thumbs {
    /// The tab, its state, and whether a channel was open.
    made_for: Option<(u64, u64, Option<ChannelId>)>,
    all: Vec<(Shown, TextureHandle)>,
}

pub(super) fn refresh(app: &mut PhotogonApp, ui: &Ui) {
    let Some(tab) = app.tab() else { return };
    let open = tab.channel_edit.as_ref().map(|e| e.id);
    let key = Some((tab.id, tab.history.state(), open));
    let kept = &app.layer_panel.channels;
    let busy = ui.input(|i| i.pointer.any_down()) || app.jobs.is_busy() || app.preview.is_some();
    if kept.made_for == key || (busy && !kept.all.is_empty()) {
        return;
    }
    let doc = tab.whole();
    let mut all = Vec::new();
    let mut add = |what: Shown, image: ColorImage| {
        let name = format!("channel {what:?}");
        let texture = ui.ctx().load_texture(name, image, TextureOptions::LINEAR);
        all.push((what, texture));
    };
    let (w, h) = size_of(&doc);
    // Of a picture with many layers only one pixel stands for each.
    let fine = if doc.layer_count() > 8 { 1 } else { 3 };
    let (w, h) = (w * fine, h * fine);
    let px: Vec<_> = places(&doc, w, h)
        .flat_map(|r| render_whole(&doc, r))
        .collect();
    let gray = |values: Vec<f32>| {
        let byte = |v: f32| Color32::from_gray((v.clamp(0.0, 1.0) * 255.0) as u8);
        ColorImage::new([w, h], values.into_iter().map(byte).collect())
    };
    let looks = places(&doc, w, h).flat_map(|r| photogon_core::composite::render_display(&doc, r));
    let looks: Vec<Color32> = looks
        .map(|p| Color32::from_rgba_unmultiplied(p[0], p[1], p[2], p[3]))
        .collect();
    add(Shown::Picture, ColorImage::new([w, h], looks));
    for plate in plates_for(&doc.info.mode) {
        add(Shown::Plate(plate), gray(plate_values(plate, &px)));
    }
    for channel in doc.channels() {
        let value = |r: IRect| f32::from(channel.plane.get(r.x, r.y)) / 255.0;
        let values = places(&doc, w, h).map(value).collect();
        add(Shown::Saved(channel.id), gray(values));
    }
    app.layer_panel.channels = Thumbs { made_for: key, all };
}

fn size_of(doc: &Document) -> (usize, usize) {
    let by = f64::from(MOST) / f64::from(doc.width.max(doc.height).max(1));
    let side = |v: u32| ((f64::from(v) * by).round() as usize).max(1);
    (side(doc.width), side(doc.height))
}

/// The pixels that are looked at, row by row.
fn places(doc: &Document, w: usize, h: usize) -> impl Iterator<Item = IRect> {
    let at = |i: usize, n: usize, all: u32| ((i as f64 + 0.5) / n as f64 * f64::from(all)) as i32;
    let (width, height) = (doc.width, doc.height);
    let all = (0..h).flat_map(move |y| (0..w).map(move |x| (x, y)));
    all.map(move |(x, y)| IRect::new(at(x, w, width), at(y, h, height), 1, 1))
}

pub(super) fn draw(app: &PhotogonApp, ui: &Ui, area: Rect, what: Shown) {
    let kept = app.layer_panel.channels.all.iter();
    let Some((_, texture)) = kept.into_iter().find(|(s, _)| *s == what) else {
        return;
    };
    let size = texture.resolution_vec2();
    let by = (area.width() / size.x).min(area.height() / size.y);
    let rect = Rect::from_center_size(area.center(), size * by.min(1.0));
    egui::Image::new((texture.id(), rect.size())).paint_at(ui, rect);
    let edge = Stroke::new(1.0, theme::border());
    ui.painter()
        .rect_stroke(rect, 0.0, edge, StrokeKind::Outside);
}
