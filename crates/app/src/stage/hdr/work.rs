//! Reading the pictures, merging them away from the window's own thread, and
//! keeping the result.

use std::path::PathBuf;

use egui::{Color32, ColorImage, Context, TextureHandle, TextureOptions, Ui};
use photogon_core::composite::render;
use photogon_core::doc::SmartWork;
use photogon_core::filter::Filter;
use photogon_core::stacking::{merge_hdr, shots};
use photogon_core::transfer::{linear_to_srgb, srgb_to_linear};
use photogon_core::transform::{Method, scale_image};
use photogon_core::{Depth, Document};

use super::{Merged, Work};
use crate::app::PhotogonApp;
use crate::commands::Command;
use crate::stage::Stage;

/// The longest side of the copy that is shown.
const SIDE: u32 = 1400;

/// Reads the files and opens the window.
pub fn load(app: &mut PhotogonApp, ctx: &Context, files: Vec<PathBuf>, align: bool) {
    let label = format!("Reading {} pictures", files.len());
    app.jobs.spawn(ctx, label, move || {
        let (shots, notes) = shots(&files);
        Box::new(move |app: &mut PhotogonApp| {
            if shots.len() < 2 {
                app.warn("There is too little to merge", notes);
                return;
            }
            app.end_sessions();
            app.stage = Some(Stage::Hdr(Box::new(Work::new(shots, align))));
            if !notes.is_empty() {
                app.warn("Some pictures could not be read", notes);
            }
        })
    });
}

pub(super) fn put(ui: &Ui, slot: &mut Option<TextureHandle>, name: &str, image: ColorImage) {
    match slot {
        Some(t) => t.set(image, TextureOptions::LINEAR),
        None => *slot = Some(ui.ctx().load_texture(name, image, TextureOptions::LINEAR)),
    }
}

/// Merges again when something changed, one run at a time.
pub(super) fn pump(app: &mut PhotogonApp, ctx: &Context, w: &mut Work) {
    if !w.stale || w.running || w.used() < 2 {
        return;
    }
    (w.stale, w.running) = (false, true);
    let some = |i: &usize| w.on[*i];
    let used: Vec<usize> = (0..w.shots.len()).filter(some).collect();
    let chosen: Vec<_> = used.iter().map(|i| w.shots[*i].clone()).collect();
    let mut how = w.how;
    how.base = how.base.and_then(|b| used.iter().position(|i| *i == b));
    let fonts = app.fonts.clone();
    app.jobs.spawn(ctx, "Merge to HDR Pro", move || {
        let mut library = fonts.library();
        let made = merge_hdr(&chosen, &how, &mut library).map(|(doc, notes)| {
            let (small, size) = small(&doc, &mut library);
            Merged {
                doc,
                notes,
                small,
                size,
            }
        });
        drop(library);
        Box::new(move |app: &mut PhotogonApp| {
            if let Some(Stage::Hdr(w)) = &mut app.stage {
                (w.running, w.made, w.redraw) = (false, made, true);
            }
        })
    });
}

fn small(
    doc: &Document,
    fonts: &mut photogon_core::text::FontLibrary,
) -> (Vec<[f32; 4]>, (i32, i32)) {
    let mut doc = doc.clone();
    let long = doc.width.max(doc.height);
    if long > SIDE {
        let side = |v: u32| (v * SIDE / long).max(1);
        let size = (side(doc.width), side(doc.height));
        scale_image(&mut doc, size, Method::Bilinear, false, fonts);
    }
    let canvas = doc.canvas();
    (render(&doc, canvas), (canvas.w, canvas.h))
}

/// The settings of the toning for a copy `by` times as large.
fn toning(w: &Work, by: f32) -> SmartWork {
    let mut fx = w.tone;
    // The radius is in pixels.
    fx.values[2] = (fx.values[2] * by).max(1.0);
    SmartWork::from(Filter::Fx(fx))
}

/// What is shown: the light of the picture, darker by so many stops, or what
/// becomes of it in fewer bits.
pub(super) fn look(made: &Merged, w: &Work) -> ColorImage {
    let (pw, ph) = (made.size.0 as usize, made.size.1 as usize);
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    let color = |c: [f32; 3], a: f32| {
        let [r, g, b] = c.map(byte);
        Color32::from_rgba_unmultiplied(r, g, b, byte(a))
    };
    if w.depth == Depth::Float {
        let less = 0.5f32.powf(w.white);
        let one = |p: &[f32; 4]| {
            let c = [p[0], p[1], p[2]].map(|v| linear_to_srgb(srgb_to_linear(v) * less));
            color(c, p[3])
        };
        return ColorImage::new([pw, ph], made.small.iter().map(one).collect());
    }
    let by = made.size.0 as f32 / made.doc.width.max(1) as f32;
    let mut doc = Document::empty(pw as u32, ph as u32);
    doc.depth = Depth::Float;
    let mut layer = photogon_core::Layer::raster(doc.allocate_id(), "HDR");
    layer.write_canvas(doc.canvas(), &made.small);
    let id = doc.insert_top(layer);
    doc.apply_work(id, &toning(w, by));
    let px = render(&doc, doc.canvas());
    let one = |p: &[f32; 4]| color([p[0], p[1], p[2]], p[3]);
    ColorImage::new([pw, ph], px.iter().map(one).collect())
}

pub(super) fn finish(app: &mut PhotogonApp, ctx: &Context, w: &mut Work) {
    let Some(made) = w.made.take() else {
        return;
    };
    let mut doc = made.doc;
    if w.depth != Depth::Float {
        if let Some(id) = doc.active {
            doc.apply_work(id, &toning(w, 1.0));
        }
        doc.set_depth(w.depth);
    } else {
        doc.become_light();
    }
    app.new_untitled(doc);
    if let Some(tab) = app.tab_mut() {
        tab.mark_unsaved();
    }
    app.warn("Merge to HDR Pro", made.notes);
    if w.finish_raw {
        app.run(ctx, Command::ConvertToSmart);
        app.run(ctx, Command::CameraRawFilter);
    }
}
