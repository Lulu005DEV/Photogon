//! OpenType feature switches for the Character panel.

use egui::{CollapsingHeader, Ui};
use photogon_core::doc::CharStyle;

/// (tag, name, on unless switched off).
const FEATURES: [(&str, &str, bool); 10] = [
    ("liga", "Standard ligatures", true),
    ("dlig", "Discretionary ligatures", false),
    ("calt", "Contextual alternates", true),
    ("frac", "Fractions", false),
    ("ordn", "Ordinals", false),
    ("swsh", "Swash", false),
    ("salt", "Stylistic alternates", false),
    ("onum", "Oldstyle figures", false),
    ("tnum", "Tabular figures", false),
    ("titl", "Titling alternates", false),
];

fn is_on(list: &[String], tag: &str, default: bool) -> bool {
    if list.iter().any(|t| t == tag) {
        return true;
    }
    if list.iter().any(|t| t.strip_prefix('-') == Some(tag)) {
        return false;
    }
    default
}

/// The feature list after the user's changes, or `None` when untouched.
pub fn show(ui: &mut Ui, style: &CharStyle) -> Option<Vec<String>> {
    let current = style.features.clone().unwrap_or_default();
    let mut next = current.clone();
    CollapsingHeader::new("OpenType features")
        .id_salt("opentype")
        .show(ui, |ui| {
            ui.weak("A feature only shows if the font has it.");
            for (tag, name, default) in FEATURES {
                let mut on = is_on(&current, tag, default);
                if ui.checkbox(&mut on, format!("{name} ({tag})")).changed() {
                    next = turned(&next, tag, default, on);
                }
            }
        });
    (next != current).then_some(next)
}

/// Every feature with whether it is on, and the list there would be with it
/// switched the other way.
pub fn switches(style: &CharStyle) -> Vec<(&'static str, bool, Vec<String>)> {
    let current = style.features.clone().unwrap_or_default();
    FEATURES
        .iter()
        .map(|&(tag, name, default)| {
            let on = is_on(&current, tag, default);
            (name, on, turned(&current, tag, default, !on))
        })
        .collect()
}

/// The list with one feature switched on or off.
fn turned(list: &[String], tag: &str, default: bool, on: bool) -> Vec<String> {
    let mut next = list.to_vec();
    next.retain(|t| t != tag && t.strip_prefix('-') != Some(tag));
    if on != default {
        next.push(if on { tag.into() } else { format!("-{tag}") });
    }
    next
}
