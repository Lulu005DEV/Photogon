//! File > File Info: what the file says about itself, and the parts of that
//! people write themselves.

use egui::{Context, ScrollArea, TextEdit, Ui};
use photogon_core::io::meta::facts::Facts;
use std::sync::Arc;

use super::{Outcome, frame_sized};
use crate::app::PhotogonApp;

pub struct FileInfo {
    tab: u64,
    facts: Facts,
    before: Facts,
    /// As typed, with commas between them.
    keywords: String,
    lines: Vec<String>,
}

impl FileInfo {
    pub fn new(app: &PhotogonApp) -> Option<Self> {
        let tab = app.tab()?;
        let facts = Facts::read(&tab.doc.info.meta);
        Some(Self {
            tab: tab.id,
            keywords: facts.keywords.join(", "),
            before: facts.clone(),
            facts,
            lines: crate::commands::file_info_lines(&tab.doc, &tab.name),
        })
    }
}

fn field(ui: &mut Ui, name: &str, text: &mut String, rows: usize) {
    let label = ui.label(name);
    let edit = if rows > 1 {
        TextEdit::multiline(text).desired_rows(rows)
    } else {
        TextEdit::singleline(text)
    };
    ui.add(edit.desired_width(f32::INFINITY))
        .labelled_by(label.id);
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut FileInfo) -> Outcome {
    let height = (ctx.content_rect().height() - 180.0).max(200.0);
    let choice = frame_sized(ctx, "File Info", "OK", 420.0, |ui| {
        ScrollArea::vertical()
            .max_height(height)
            .min_scrolled_height(height)
            .show(ui, |ui| {
                field(ui, "Title", &mut d.facts.title, 1);
                field(ui, "Author", &mut d.facts.author, 1);
                field(ui, "Description", &mut d.facts.description, 3);
                field(ui, "Keywords (commas between them)", &mut d.keywords, 1);
                field(ui, "Copyright", &mut d.facts.copyright, 1);
                ui.add_space(6.0);
                ui.separator();
                for line in &d.lines {
                    ui.weak(line);
                }
            });
    });
    match choice {
        Some(true) => {
            keep(app, d);
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}

fn keep(app: &mut PhotogonApp, d: &mut FileInfo) {
    let words = d.keywords.split([',', ';']).map(str::trim);
    d.facts.keywords = words.filter(|w| !w.is_empty()).map(str::to_owned).collect();
    if d.facts == d.before {
        return;
    }
    if let Some(tab) = app.tabs.iter_mut().find(|t| t.id == d.tab) {
        tab.edit("File Info", |doc| {
            d.facts.write(Arc::make_mut(&mut doc.info.meta));
        });
    }
}
