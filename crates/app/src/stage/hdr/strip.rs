//! The pictures along the bottom: which are used, and which one moving things
//! are taken from.

use egui::{Color32, ColorImage, ScrollArea, Sense, Stroke, StrokeKind, TextureOptions, Ui, vec2};
use photogon_core::IRect;
use photogon_core::composite::render_look;
use photogon_core::stacking::Shot;

use super::Work;
use crate::theme;

const TALL: f32 = 66.0;

fn small(shot: &Shot) -> ColorImage {
    let (w, h) = (shot.doc.width as i32, shot.doc.height as i32);
    let step = (h / 132).max(1);
    let (pw, ph) = ((w / step).max(1), (h / step).max(1));
    let mut px = Vec::with_capacity((pw * ph) as usize);
    for y in 0..ph {
        let row = render_look(&shot.doc, IRect::new(0, y * step, w, 1));
        let one = |x: i32| {
            let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            let [r, g, b, a] = row[(x * step) as usize].map(byte);
            Color32::from_rgba_unmultiplied(r, g, b, a)
        };
        px.extend((0..pw).map(one));
    }
    ColorImage::new([pw as usize, ph as usize], px)
}

/// The light of each picture in stops, seen from the middle one.
fn stops(shots: &[Shot]) -> Option<Vec<f64>> {
    let mut all = Vec::new();
    for s in shots {
        all.push(s.light?.log2());
    }
    let mut sorted = all.clone();
    sorted.sort_by(f64::total_cmp);
    let middle = *sorted.get(sorted.len() / 2)?;
    Some(all.into_iter().map(|l| l - middle).collect())
}

pub(super) fn show(ui: &mut Ui, w: &mut Work) {
    if w.thumbs.is_empty() {
        let load = |s: &Shot| {
            let options = TextureOptions::LINEAR;
            ui.ctx()
                .load_texture(format!("hdr-{}", s.name), small(s), options)
        };
        w.thumbs = w.shots.iter().map(load).collect();
    }
    let light = stops(&w.shots);
    ScrollArea::horizontal().show(ui, |ui| {
        ui.horizontal_top(|ui| {
            for i in 0..w.shots.len() {
                ui.vertical(|ui| one(ui, w, i, light.as_ref().map(|l| l[i])));
            }
        });
    });
}

fn one(ui: &mut Ui, w: &mut Work, i: usize, light: Option<f64>) {
    let size = w.thumbs[i].resolution_vec2();
    let size = vec2(size.x / size.y * TALL, TALL);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let name = w.shots[i].name.clone();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, &name));
    let dim = if w.on[i] {
        Color32::WHITE
    } else {
        Color32::from_white_alpha(70)
    };
    egui::Image::new(&w.thumbs[i]).tint(dim).paint_at(ui, rect);
    if w.how.ghosts && w.how.base == Some(i) {
        let line = Stroke::new(2.0, theme::accent());
        ui.painter()
            .rect_stroke(rect, 0.0, line, StrokeKind::Inside);
    }
    let tip = "Click to take moving things from this picture";
    if response.on_hover_text(tip).clicked() && w.how.ghosts && w.on[i] {
        w.how.base = (w.how.base != Some(i)).then_some(i);
        w.stale = true;
    }
    let words = light.map_or(name.clone(), |l| format!("EV {l:+.2}"));
    if ui
        .checkbox(&mut w.on[i], words)
        .on_hover_text(name)
        .changed()
    {
        w.stale = true;
    }
}
