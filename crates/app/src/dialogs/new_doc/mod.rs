//! New Document: sizes to choose from on the left, the details on the right.

mod build;
mod cards;
mod details;

use egui::{Context, vec2};

pub use build::{Fill, NewDocument, NewMode, SavedSize};

use super::{Outcome, last_line, modal};
use crate::app::PhotogonApp;

/// Sizes kept under Recent.
const RECENT: usize = 9;

impl NewDocument {
    /// How the window starts: in the preferred unit, or as large as the
    /// picture on the clipboard.
    pub fn for_app(app: &PhotogonApp) -> Self {
        let mut d = Self::in_unit(app.settings.view.dialog_unit);
        d.name = app.untitled_name();
        let ours = app.clipboard.as_ref().map(|c| (c.rect.w, c.rect.h));
        let size = (app.clipboard_reader)()
            .map(|image| (image.width() as i32, image.height() as i32))
            .or(ours);
        d.clipboard = size
            .filter(|s| s.0 > 0 && s.1 > 0)
            .map(|s| (s.0 as u32, s.1 as u32));
        if let Some((w, h)) = d.clipboard {
            let unit = photogon_core::units::Unit::Pixels;
            d.use_size(f64::from(w), f64::from(h), unit, 72.0);
        }
        d
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut NewDocument) -> Outcome {
    let room = ctx.content_rect().size() - vec2(80.0, 150.0);
    let width = room.x.min(960.0);
    let height = room.y.clamp(240.0, 480.0);
    let mut press = None;
    let closed = modal(ctx, width, |ui| {
        ui.heading("New Document");
        ui.add_space(4.0);
        ui.horizontal_top(|ui| {
            ui.set_height(height);
            let left = (width - 300.0).max(200.0);
            ui.vertical(|ui| {
                ui.set_width(left);
                cards::show(app, ui, d, height - 40.0);
            });
            ui.separator();
            ui.vertical(|ui| {
                ui.set_width(270.0);
                egui::ScrollArea::vertical()
                    .id_salt("details")
                    .max_height(height)
                    .min_scrolled_height(height)
                    .show(ui, |ui| details::show(app, ui, d));
            });
        });
        ui.separator();
        last_line(ui, |ui| {
            if ui.button("Create").clicked() {
                press = Some(true);
            }
            if ui.button("Close").clicked() {
                press = Some(false);
            }
        });
    });
    let typing = ctx.text_edit_focused();
    if press.is_none()
        && !typing
        && !crate::color_picker::is_open(ctx)
        && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter))
    {
        press = Some(true);
    }
    match press {
        Some(true) => {
            create(app, d);
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None if closed => Outcome::Close,
        None => Outcome::Keep,
    }
}

fn create(app: &mut PhotogonApp, d: &NewDocument) {
    let (doc, note) = d.build([app.foreground, app.background]);
    let name = d.name.trim();
    app.new_named(doc, (!name.is_empty()).then(|| name.to_owned()));
    let used = d.saved(size_name(d));
    let recent = &mut app.settings.new_recent;
    recent.retain(|s| s.name != used.name);
    recent.insert(0, used);
    recent.truncate(RECENT);
    if let Some(note) = note {
        app.status = note;
    }
}

/// A size in words, for a card without a name of its own.
fn size_name(d: &NewDocument) -> String {
    let tidy = |v: f64| {
        let text = format!("{v:.2}");
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    };
    format!("{} × {} {}", tidy(d.width), tidy(d.height), d.unit.short())
}
