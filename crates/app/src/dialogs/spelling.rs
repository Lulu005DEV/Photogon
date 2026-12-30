//! Check Spelling: walks the misspelled words of every text layer.

use egui::{Context, ScrollArea, TextEdit};
use photogon_core::doc::LayerKind;
use photogon_core::text::search::{Hit, Options, replace_all, replace_hit};

use super::{Outcome, frame};
use crate::app::PhotogonApp;

#[derive(Default)]
pub struct SpellDialog {
    /// What the word becomes when Change is pressed.
    change_to: String,
    /// The word the suggestions were made for.
    shown: String,
}

struct Mistake {
    name: String,
    hit: Hit,
    word: String,
}

fn first_mistake(app: &mut PhotogonApp) -> Option<Mistake> {
    app.speller()?;
    let speller = app.speller.as_ref()?;
    let tab = app.tab()?;
    for layer in tab.doc.layers() {
        let LayerKind::Text(spec) = &layer.props.kind else {
            continue;
        };
        if spec.no_language {
            continue;
        }
        if let Some(range) = speller.mistakes(&spec.text).into_iter().next() {
            let word = spec
                .text
                .chars()
                .skip(range.start)
                .take(range.len())
                .collect();
            return Some(Mistake {
                name: layer.props.name.clone(),
                hit: Hit {
                    layer: layer.id,
                    range,
                },
                word,
            });
        }
    }
    None
}

#[derive(PartialEq)]
enum Act {
    None,
    Change,
    ChangeAll,
    Ignore,
    Add,
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut SpellDialog) -> Outcome {
    let mistake = first_mistake(app);
    let suggestions = mistake
        .as_ref()
        .and_then(|m| app.speller.as_ref().map(|s| s.suggest(&m.word)))
        .unwrap_or_default();
    if let Some(m) = &mistake
        && d.shown != m.word
    {
        d.shown.clone_from(&m.word);
        d.change_to = suggestions.first().cloned().unwrap_or_default();
    }
    let mut act = Act::None;
    let choice = frame(ctx, "Check Spelling", "Done", |ui| {
        let Some(m) = &mistake else {
            ui.label("No misspelled words found in the text layers.");
            ui.weak(
                "American English dictionary. Words with digits and ALL CAPS words are skipped.",
            );
            return;
        };
        ui.label("Not in dictionary:");
        ui.heading(&m.word);
        ui.weak(format!("In layer \u{201c}{}\u{201d}", m.name));
        ui.horizontal(|ui| {
            let label = ui.label("Change to");
            ui.add(TextEdit::singleline(&mut d.change_to).desired_width(180.0))
                .labelled_by(label.id);
        });
        ScrollArea::vertical()
            .max_height(110.0)
            .min_scrolled_height(110.0)
            .show(ui, |ui| {
                for s in &suggestions {
                    if ui.selectable_label(*s == d.change_to, s).clicked() {
                        d.change_to.clone_from(s);
                    }
                }
                if suggestions.is_empty() {
                    ui.weak("No suggestions.");
                }
            });
        ui.horizontal_wrapped(|ui| {
            for (name, a) in [
                ("Change", Act::Change),
                ("Change All", Act::ChangeAll),
                ("Ignore", Act::Ignore),
                ("Add to dictionary", Act::Add),
            ] {
                if ui.button(name).clicked() {
                    act = a;
                }
            }
        });
    });
    if let Some(m) = mistake {
        apply(app, d, &m, &act);
    }
    match choice {
        Some(_) => Outcome::Close,
        None => Outcome::Keep,
    }
}

fn apply(app: &mut PhotogonApp, d: &SpellDialog, m: &Mistake, act: &Act) {
    let fonts = app.fonts.clone();
    let with = d.change_to.clone();
    match act {
        Act::None => {}
        Act::Change => {
            if let Some(tab) = app.tab_mut() {
                tab.edit("Check Spelling", |doc| {
                    replace_hit(doc, &m.hit, &with, &mut fonts.library());
                });
            }
        }
        Act::ChangeAll => {
            let word = m.word.clone();
            let options = Options {
                match_case: true,
                whole_word: true,
            };
            if let Some(tab) = app.tab_mut() {
                tab.edit("Check Spelling", |doc| {
                    replace_all(doc, &word, &with, options, &mut fonts.library());
                });
            }
        }
        Act::Ignore => {
            if let Some(s) = app.speller.as_mut() {
                s.ignore(&m.word);
            }
        }
        Act::Add => {
            if let Some(s) = app.speller.as_mut() {
                s.add(&m.word);
            }
        }
    }
}
