//! Find and Replace Text across the text layers of the document.

use egui::{Context, TextEdit};
use photogon_core::LayerId;
use photogon_core::text::search::{Options, find, replace_all};

use super::{Outcome, frame};
use crate::app::PhotogonApp;

#[derive(Default)]
pub struct FindDialog {
    pub query: String,
    pub with: String,
    pub options: Options,
    /// Where "Find next" last stopped.
    next: usize,
}

/// The layers holding matches, top first, and the match count.
fn summary(app: &PhotogonApp, d: &FindDialog) -> (Vec<LayerId>, usize) {
    let Some(tab) = app.tab() else {
        return (Vec::new(), 0);
    };
    let hits = find(&tab.doc, &d.query, d.options);
    let mut layers: Vec<LayerId> = hits.iter().map(|h| h.layer).collect();
    layers.dedup();
    (layers, hits.len())
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut FindDialog) -> Outcome {
    let (layers, count) = summary(app, d);
    let mut next = false;
    let choice = frame(ctx, "Find and Replace Text", "Replace All", |ui| {
        ui.horizontal(|ui| {
            let label = ui.label("Find");
            let edit = ui.add(TextEdit::singleline(&mut d.query).desired_width(220.0));
            let edit = edit.labelled_by(label.id);
            // Start in the Find box, but never take focus back from Replace.
            if ui.memory(|m| m.focused().is_none()) {
                edit.request_focus();
            }
        });
        ui.horizontal(|ui| {
            let label = ui.label("Replace with");
            ui.add(TextEdit::singleline(&mut d.with).desired_width(180.0))
                .labelled_by(label.id);
        });
        ui.checkbox(&mut d.options.match_case, "Match case");
        ui.checkbox(&mut d.options.whole_word, "Whole word");
        if d.query.is_empty() {
            ui.weak("Type something to find.");
        } else {
            ui.label(format!(
                "{count} match{} in {} text layer{}",
                if count == 1 { "" } else { "es" },
                layers.len(),
                if layers.len() == 1 { "" } else { "s" },
            ));
        }
        next = ui
            .add_enabled(!layers.is_empty(), egui::Button::new("Find next layer"))
            .clicked();
    });
    if next && !layers.is_empty() {
        let id = layers[d.next % layers.len()];
        d.next += 1;
        if let Some(tab) = app.tab_mut() {
            tab.doc.active = Some(id);
            tab.chosen.clear();
        }
    }
    match choice {
        Some(true) => {
            replace(app, d);
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}

fn replace(app: &mut PhotogonApp, d: &FindDialog) {
    if d.query.is_empty() {
        return;
    }
    let fonts = app.fonts.clone();
    let (query, with, options) = (d.query.clone(), d.with.clone(), d.options);
    let done = app.tab_mut().map_or(0, |tab| {
        tab.edit("Find and Replace Text", |doc| {
            replace_all(doc, &query, &with, options, &mut fonts.library())
        })
    });
    app.status = match done {
        0 => "Nothing to replace.".into(),
        1 => "Replaced 1 occurrence.".into(),
        n => format!("Replaced {n} occurrences."),
    };
}
