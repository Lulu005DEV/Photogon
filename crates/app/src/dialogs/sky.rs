//! Sky Replacement (basic): a built-in or chosen sky goes over the sky that
//! Select Sky finds, as a new masked layer. The canvas shows it right away.

use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use crate::widgets::Slider;
use egui::Context;
use photogon_ai::{Kit, Model};
use photogon_core::Document;
use photogon_core::composite::flatten_px;
use photogon_core::io;
use photogon_core::segment::{
    Image, SkyPreset, SkySettings, refine_sky, render_preset, replace_found_sky,
};

use super::Outcome;
use super::frame::beside_canvas;
use crate::app::PhotogonApp;
use crate::commands::select_more::found;

/// Largest side of a chosen sky; bigger pictures are reduced.
const LARGEST: usize = 3000;

#[derive(Clone)]
enum Source {
    Preset(SkyPreset),
    File(String, Arc<Image>),
}

impl PartialEq for Source {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Preset(a), Self::Preset(b)) => a == b,
            (Self::File(_, a), Self::File(_, b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

/// What takes long and does not change with the settings.
#[derive(Default)]
struct Made {
    /// Where the old sky is; nothing inside when there is none.
    old: Option<Option<Vec<f32>>>,
    /// The new one as large as the picture.
    new: Option<(SkyPreset, Arc<Image>)>,
}

pub struct SkyDialog {
    made: Arc<Mutex<Made>>,
    /// The preview has begun, and what it was asked for last.
    begun: bool,
    shown: Option<(Source, SkySettings)>,
    preview: bool,
    source: Source,
    shift_edge: i32,
    fade: i32,
    /// Hundredths of a stop.
    brightness: i32,
    scale: u32,
    pan: (u32, u32),
    flip: bool,
    load: bool,
    note: String,
}

impl Default for SkyDialog {
    fn default() -> Self {
        Self {
            made: Arc::default(),
            begun: false,
            shown: None,
            preview: true,
            source: Source::Preset(SkyPreset::Clear),
            shift_edge: 0,
            fade: 2,
            brightness: 0,
            scale: 100,
            pan: (50, 0),
            flip: false,
            load: false,
            note: String::new(),
        }
    }
}

impl SkyDialog {
    /// Whether the search has ended without a sky.
    fn is_without(&self) -> bool {
        let made = self.made.try_lock();
        made.is_ok_and(|m| matches!(m.old, Some(None)))
    }

    fn settings(&self) -> SkySettings {
        SkySettings {
            shift_edge: self.shift_edge as f32,
            fade: self.fade as f32,
            brightness: self.brightness as f32 / 100.0,
            scale: self.scale as f32 / 100.0,
            pan: (self.pan.0 as f32 / 100.0, self.pan.1 as f32 / 100.0),
            flip: self.flip,
        }
    }
}

/// A picture as straight colour, reduced if it is very large.
fn read_sky(path: &Path) -> Result<Image, String> {
    let loaded = io::open(path).map_err(|e| e.to_string())?;
    let doc = loaded.doc;
    let px = flatten_px(&doc)
        .iter()
        .map(|p| {
            let a = p[3].clamp(0.0, 1.0);
            [0, 1, 2].map(|c| p[c].clamp(0.0, 1.0) * a + (1.0 - a))
        })
        .collect();
    let image = Image::new(doc.width as usize, doc.height as usize, px);
    Ok(image.reduced(LARGEST).0)
}

fn answer_load(app: &mut PhotogonApp, d: &mut SkyDialog) {
    if !std::mem::take(&mut d.load) {
        return;
    }
    let Some(path) = app.picker.open(None) else {
        return;
    };
    match read_sky(&path) {
        Ok(image) => {
            let name = path
                .file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into());
            d.source = Source::File(name, Arc::new(image));
            d.note.clear();
        }
        Err(why) => d.note = format!("Could not use that file: {why}"),
    }
}

fn controls(ui: &mut egui::Ui, d: &mut SkyDialog) {
    for preset in SkyPreset::ALL {
        let on = matches!(d.source, Source::Preset(p) if p == preset);
        if ui.selectable_label(on, preset.label()).clicked() {
            d.source = Source::Preset(preset);
        }
    }
    ui.horizontal(|ui| {
        d.load |= ui.button("Image file…").clicked();
        if let Source::File(name, _) = &d.source {
            ui.label(name);
        }
    });
    if !d.note.is_empty() {
        ui.colored_label(ui.visuals().warn_fg_color, &d.note);
    }
    ui.separator();
    ui.add(Slider::new(&mut d.shift_edge, -30..=30).text("Shift edge px"));
    ui.add(Slider::new(&mut d.fade, 0..=40).text("Fade edge px"));
    ui.add(Slider::new(&mut d.brightness, -200..=200).text("Brightness"));
    ui.add(Slider::new(&mut d.scale, 100..=300).text("Scale %"));
    ui.add(Slider::new(&mut d.pan.0, 0..=100).text("Across %"));
    ui.add(Slider::new(&mut d.pan.1, 0..=100).text("Down %"));
    ui.checkbox(&mut d.flip, "Flip horizontally");
    if d.is_without() {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            "No sky was found in this picture.",
        );
    }
    ui.weak("Finds the sky with Select Sky. The ground is not relit.");
}

/// Lays the new sky over the old one. False if there is none.
fn lay(
    doc: &mut Document,
    made: &Mutex<Made>,
    kit: Option<&Kit>,
    how: &(Source, SkySettings),
) -> bool {
    let mut made = made.lock().unwrap_or_else(PoisonError::into_inner);
    let old = made.old.get_or_insert_with(|| {
        let (mut mask, _) = found(doc, true, kit)?;
        refine_sky(&mut mask, &Image::from_doc(doc, doc.canvas()));
        Some(mask)
    });
    let Some(mask) = old.clone() else {
        return false;
    };
    let sky = match &how.0 {
        Source::File(_, image) => image.clone(),
        Source::Preset(p) => {
            let ready = made.new.take().filter(|n| n.0 == *p);
            let (w, h) = (doc.width as usize, doc.height as usize);
            let ready = ready.unwrap_or_else(|| (*p, Arc::new(render_preset(*p, w, h))));
            made.new.insert(ready).1.clone()
        }
    };
    drop(made);
    replace_found_sky(doc, &sky, &how.1, &mask).is_some()
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut SkyDialog) -> Outcome {
    if !std::mem::replace(&mut d.begun, true) && !app.begin_preview() {
        return Outcome::Close;
    }
    let choice = beside_canvas(ctx, "Sky Replacement (basic)", 320.0, |ui| {
        controls(ui, d);
        if ui.checkbox(&mut d.preview, "Preview").changed() {
            app.show_preview_on_canvas(d.preview);
        }
    });
    answer_load(app, d);
    let how = (d.source.clone(), d.settings());
    // The model finds the old sky if there is one.
    let (kit, made) = (app.model(Model::Object), d.made.clone());
    let asked = how.clone();
    let work = move |doc: &mut Document| lay(doc, &made, kit.as_deref(), &asked);
    if d.shown.as_ref() != Some(&how) {
        d.shown = Some(how);
        let work = work.clone();
        app.update_preview_final(
            ctx,
            Arc::new(move |doc| {
                work(doc);
            }),
        );
    }
    match choice {
        Some(true) if d.is_without() => {
            app.cancel_preview();
            app.status = "Sky Replacement: no sky was found.".into();
            Outcome::Close
        }
        Some(true) => {
            app.commit_result(ctx, "Sky Replacement", work);
            Outcome::Close
        }
        Some(false) => {
            app.cancel_preview();
            Outcome::Close
        }
        None => Outcome::Keep,
    }
}
