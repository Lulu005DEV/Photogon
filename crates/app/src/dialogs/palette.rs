//! Command search (Ctrl+F): type a few letters of a command, press Enter.

use egui::{Context, Id, Key, Modal, Modifiers, ScrollArea, TextEdit};

use super::Outcome;
use super::palette_entry::{Entry, full_name};
use crate::app::PhotogonApp;
use crate::commands::{Command, fx};
use crate::panels::PanelItem;
use crate::tools::Tool;
use crate::workspace::layout::PanelId;
use photogon_core::filter::fx::FxKind;

/// How many matches are listed.
const MAX_SHOWN: usize = 14;

#[derive(Default)]
pub struct Palette {
    pub query: String,
    pub choice: usize,
    focused: bool,
}

/// How well a name fits the query: 0 is the very name, then names that begin
/// with it, then those with a word that is it or begins with it, then the
/// rest.
fn distance(label: &str, query: &str) -> usize {
    let plain = |s: &str| {
        s.trim_end_matches('…')
            .replace(" (basic)", "")
            .replace("… (", " (")
            .to_lowercase()
    };
    let (label, query) = (plain(label), query.trim().to_lowercase());
    // "Tool: Move" is found by "Move".
    let name = label.split_once(": ").map_or(label.as_str(), |n| n.1);
    let words = || name.split([' ', '/', '-']);
    match () {
        () if name == query => 0,
        () if name.starts_with(&query) => 1,
        () if words().any(|w| w == query) => 2,
        () if words().any(|w| w.starts_with(&query)) => 3,
        () => 4,
    }
}

/// Commands whose name contains every word of the query. Every command with an
/// empty query. The search command itself is left out.
pub fn matches(query: &str) -> Vec<Command> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    Command::ALL
        .iter()
        .copied()
        .filter(|&c| c != Command::CommandSearch)
        .filter(|c| {
            let label = full_name(*c).to_lowercase();
            words.iter().all(|w| label.contains(w.as_str()))
        })
        .collect()
}

fn words(query: &str) -> Vec<String> {
    query.split_whitespace().map(str::to_lowercase).collect()
}

fn contains_all(words: &[String], label: &str) -> bool {
    let label = label.to_lowercase();
    words.iter().all(|w| label.contains(w.as_str()))
}

/// Filters whose name contains every word of the query.
fn filter_matches(query: &str) -> Vec<FxKind> {
    let words = words(query);
    // Two of them are commands and found as such.
    let own = [FxKind::AdaptiveWide, FxKind::LensCorrection];
    FxKind::ALL
        .iter()
        .copied()
        .filter(|k| !own.contains(k) && contains_all(&words, k.label()))
        .collect()
}

/// Everything that is not a command or filter, in the order it is listed.
fn others(app: &PhotogonApp, query: &str) -> Vec<(Entry, bool)> {
    let words = words(query);
    let tools = Tool::ALL.iter().map(|&t| (Entry::Tool(t), t.available()));
    let panels = PanelId::ALL.iter().map(|&p| (Entry::Panel(p), true));
    let spaces = app
        .settings
        .workspaces
        .names()
        .into_iter()
        .map(|n| (Entry::Workspace(n), true));
    let items = PanelItem::ALL.iter();
    let items = items.map(|&i| (Entry::Item(i), i.enabled(app)));
    items
        .chain(tools)
        .chain(panels)
        .chain(spaces)
        .filter(|(e, _)| contains_all(&words, &e.label()))
        .collect()
}

/// The matches that can run now come first.
fn listed(app: &PhotogonApp, query: &str) -> Vec<(Entry, bool)> {
    let mut found: Vec<(Entry, bool)> = matches(query)
        .into_iter()
        .map(|c| (Entry::Command(c), c.enabled(app)))
        .chain(
            filter_matches(query)
                .into_iter()
                .map(|k| (Entry::Filter(k), fx::enabled(app, k))),
        )
        .chain(others(app, query))
        .collect();
    found.sort_by_key(|(entry, on)| (!on, distance(&entry.label(), query)));
    found.truncate(MAX_SHOWN);
    found
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, state: &mut Palette) -> Outcome {
    let found = listed(app, &state.query);
    let last = found.len().saturating_sub(1);
    let (down, up, enter) = ctx.input_mut(|i| {
        (
            i.consume_key(Modifiers::NONE, Key::ArrowDown),
            i.consume_key(Modifiers::NONE, Key::ArrowUp),
            i.consume_key(Modifiers::NONE, Key::Enter),
        )
    });
    if down {
        state.choice += 1;
    }
    if up {
        state.choice = state.choice.saturating_sub(1);
    }
    state.choice = state.choice.min(last);

    let picked = enter.then(|| found.get(state.choice)).flatten();
    let mut run = picked.filter(|(_, on)| *on).map(|(e, _)| e.clone());
    let modal = Modal::new(Id::unique("command-search")).show(ctx, |ui| {
        ui.set_width(400.0);
        let edit = TextEdit::singleline(&mut state.query)
            .hint_text("Type a command…")
            .desired_width(f32::INFINITY);
        let edit = ui.add(edit);
        if !state.focused {
            edit.request_focus();
            state.focused = true;
        }
        if edit.changed() {
            state.choice = 0;
        }
        ScrollArea::vertical()
            .max_height(320.0)
            .min_scrolled_height(320.0)
            .show(ui, |ui| {
                if found.is_empty() {
                    ui.weak("No command matches.");
                }
                for (i, (entry, enabled)) in found.iter().enumerate() {
                    let keys = match entry {
                        Entry::Command(c) => app.keymap.first(*c),
                        _ => None,
                    }
                    .map(|s| format!("   {}", crate::settings::shortcut_text(ctx, s)))
                    .unwrap_or_default();
                    let mut name = entry.label();
                    if entry.model().is_some_and(|m| app.model(m).is_some()) {
                        name = name.replace(" (basic)", "");
                    }
                    let text = format!("{name}{keys}");
                    let row = ui.add_enabled_ui(*enabled, |ui| {
                        ui.selectable_label(i == state.choice, text).clicked()
                    });
                    if row.inner {
                        run = Some(entry.clone());
                    }
                }
            });
    });
    let done = modal.should_close() || run.is_some();
    if let Some(entry) = run {
        entry.run(app, ctx);
    }
    if done { Outcome::Close } else { Outcome::Keep }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn select_subject_is_found_by_its_whole_name() {
        assert_eq!(matches("select subject"), [Command::SelectSubject]);
        assert_eq!(matches("subject"), [Command::SelectSubject]);
    }
}
