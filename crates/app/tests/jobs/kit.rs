//! What every job needs: pictures to work on, dialogs filled in by their
//! labels, and a look at the result.

use std::path::PathBuf;

use egui::{Key, Modifiers};
use egui_kittest::kittest::{NodeT, Queryable};
use photogon::commands::Command as C;
use photogon::files::{FilePicker, Filter};
use photogon_core::{Document, LayerId};

pub use super::common::{
    App, choose, click, click_apart, drag, frames, mouse, only_panel, only_panels, pixel,
    run_command, settle, text_layer,
};

/// The folder with photos and for results, if somebody wants to look.
fn folder() -> Option<PathBuf> {
    std::env::var_os("PHOTOGON_JOBS").map(PathBuf::from)
}

/// A photo from the folder at `width`, or else a drawn landscape.
pub fn photo(name: &str, width: u32, height: u32) -> Document {
    let file = folder().map(|f| f.join(name)).filter(|f| f.exists());
    let Some(file) = file else {
        return landscape(width, height);
    };
    let mut doc = photogon_core::io::open(&file).unwrap().doc;
    let mut fonts = photogon_core::text::FontLibrary::new(Vec::new());
    photogon_core::transform::resize_image(&mut doc, width, height, &mut fonts);
    doc
}

/// Sky, a sun, a hill and a dark tree, with a little grain.
fn landscape(w: u32, h: u32) -> Document {
    let mut doc = Document::new(w, h, Some([255; 4]));
    let area = doc.canvas();
    let mut n = 1u32;
    doc.active_layer_mut()
        .unwrap()
        .pixels
        .update_rect(area, |x, y, _| {
            n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let grain = ((n >> 24) as f32 / 255.0 - 0.5) * 0.04;
            let (u, v) = (x as f32 / w as f32, y as f32 / h as f32);
            let hill = 0.65 + 0.08 * (u * 7.0).sin();
            let sun = ((u - 0.7).powi(2) + ((v - 0.25) * 0.8).powi(2)).sqrt() < 0.08;
            let tree = (u - 0.3).abs() < 0.12 * (1.0 - (v - 0.5).abs() * 3.0).max(0.0);
            let c = match () {
                () if tree => [0.12, 0.22, 0.10],
                () if sun => [1.0, 0.95, 0.7],
                () if v > hill => [0.45, 0.55 - 0.2 * (v - hill), 0.25],
                () => [0.45 + 0.3 * v, 0.62 + 0.2 * v, 0.9],
            };
            let c = c.map(|c| (c + grain).clamp(0.0, 1.0));
            [c[0], c[1], c[2], 1.0]
        });
    doc
}

pub fn open(doc: Document) -> App {
    let mut h = super::common::harness();
    h.state_mut().settings.look.task_bar = false;
    add(&mut h, doc);
    h
}

/// Adds a picture as it comes from a camera: one layer, the Background.
pub fn add(h: &mut App, mut doc: Document) {
    if doc.layer_count() == 1 {
        let layer = doc.active_layer_mut().unwrap();
        (layer.props.name, layer.props.background) = ("Background".into(), true);
    }
    h.state_mut().new_untitled(doc);
    settle(h);
}

pub fn doc(h: &App) -> &Document {
    &h.state().tab().unwrap().doc
}

pub fn change(h: &mut App, f: impl FnOnce(&mut Document)) {
    h.state_mut().tab_mut().unwrap().edit("Test", f);
    settle(h);
}

pub fn active(h: &App) -> LayerId {
    doc(h).active.unwrap()
}

/// The layer called `name` becomes the active one.
pub fn pick(h: &mut App, name: &str) {
    let id = doc(h).layers().find(|l| l.props.name == name);
    let id = id.map(|l| l.id).unwrap();
    let tab = h.state_mut().tab_mut().unwrap();
    (tab.doc.active, tab.chosen, tab.mask_of) = (Some(id), vec![id], None);
    settle(h);
}

pub fn rename(h: &mut App, name: &str) {
    change(h, |d| {
        d.active_layer_mut().unwrap().props.name = name.to_owned();
    });
}

/// Types a number (or words) into the field with this label.
pub fn set(h: &mut App, label: &str, value: &str) {
    h.get_all_by_label(label).last().unwrap().click();
    settle(h);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    settle(h);
    h.get_all_by_label(label).last().unwrap().type_text(value);
    h.key_press(Key::Tab);
    settle(h);
}

/// Runs a command that opens a dialog, fills it in and says OK.
pub fn with(h: &mut App, command: C, fields: &[(&str, &str)]) {
    run_command(h, command);
    frames(h);
    for (label, value) in fields {
        set(h, label, value);
    }
    ok(h);
}

pub fn ok(h: &mut App) {
    click(h, "OK");
    settle(h);
    frames(h);
    assert!(h.state().dialog.is_none(), "the dialog is done");
}

/// The filter with this name, from the command search.
pub fn filter(h: &mut App, kind: photogon_core::filter::fx::FxKind) {
    let ctx = h.ctx.clone();
    h.state_mut().run_fx(&ctx, kind);
    settle(h);
    frames(h);
}

pub fn brush(h: &mut App, size: f32, hardness: f32, color: [u8; 4]) {
    choose(h, photogon::tools::Tool::Brush);
    let brush = &mut h.state_mut().tools.options.brush;
    (brush.size, brush.hardness) = (size, hardness);
    h.state_mut().foreground = color;
}

/// Answers every file dialog with one path.
pub struct Files(pub PathBuf);

impl FilePicker for Files {
    fn open(&mut self, _: Option<&eframe::Frame>) -> Option<PathBuf> {
        Some(self.0.clone())
    }

    fn open_kind(&mut self, _: Option<&eframe::Frame>, _: &[Filter]) -> Option<PathBuf> {
        Some(self.0.clone())
    }

    fn save(&mut self, _: Option<&eframe::Frame>, _: &str, _: &[Filter]) -> Option<PathBuf> {
        Some(self.0.clone())
    }
}

pub fn answers(h: &mut App, name: &str) -> PathBuf {
    let path = super::common::temp_path(name);
    h.state_mut().picker = Box::new(Files(path.clone()));
    path
}

/// Writes the picture to the folder, if there is one.
pub fn show(h: &App, name: &str) {
    if let Some(folder) = folder() {
        let file = folder.join("made").join(name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let png = photogon_core::io::ExportFormat::Png;
        photogon_core::io::export(doc(h), &file, png).unwrap();
    }
}

/// How many pixels the picture has that `is` likes.
pub fn count(h: &App, is: impl Fn([u8; 4]) -> bool) -> usize {
    let px = photogon_core::composite::render_display(doc(h), doc(h).canvas());
    px.into_iter().filter(|p| is(*p)).count()
}

/// Whether a label is somewhere on screen.
pub fn sees(h: &App, label: &str) -> bool {
    h.query_all_by_label(label)
        .next()
        .is_some_and(|n| !n.accesskit_node().is_disabled())
}

/// Every label on screen, for finding out what a dialog calls something.
pub fn labels(h: &App) -> String {
    let all = h.root().children_recursive();
    let named = all.filter_map(|n| n.accesskit_node().label());
    named.collect::<Vec<_>>().join(" | ")
}
