//! PostScript names of the installed faces. PSD files name fonts that way, so
//! saving and opening editable text needs to translate both ways.
//!
//! The table describes the fonts of the most recent `FontLibrary` and is
//! kept here because file code has no library at hand.

use std::sync::{PoisonError, RwLock};

use super::faces;
pub use super::faces::{Choice, FaceName};
use crate::doc::TextSpec;

static TABLE: RwLock<Vec<FaceName>> = RwLock::new(Vec::new());
/// The family used for text that names none.
static FALLBACK: RwLock<Option<String>> = RwLock::new(None);

/// Replaces the table.
pub fn publish(list: Vec<FaceName>, fallback: Option<&str>) {
    *FALLBACK.write().unwrap_or_else(PoisonError::into_inner) = fallback.map(str::to_owned);
    *TABLE.write().unwrap_or_else(PoisonError::into_inner) = list;
}

fn family_or_fallback(family: &str) -> Option<String> {
    if family.is_empty() {
        FALLBACK
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    } else {
        Some(family.to_owned())
    }
}

/// The face that `family` with these settings resolves to, if the family is
/// installed. An empty family means the fallback.
pub fn face(family: &str, style: &str, bold: bool, italic: bool) -> Option<Choice> {
    let family = family_or_fallback(family)?;
    let table = TABLE.read().unwrap_or_else(PoisonError::into_inner);
    faces::choose(&table, &family, style, bold, italic)
}

/// The style names of a family, for its style menu.
pub fn styles(family: &str) -> Vec<String> {
    let Some(family) = family_or_fallback(family) else {
        return Vec::new();
    };
    let table = TABLE.read().unwrap_or_else(PoisonError::into_inner);
    faces::styles(&table, &family)
}

/// The family and settings of a face given by PostScript name.
pub fn from_postscript(name: &str) -> Option<FaceName> {
    let table = TABLE.read().unwrap_or_else(PoisonError::into_inner);
    // A variable font lists its own weight last.
    table.iter().rev().find(|f| f.postscript == name).cloned()
}

/// How a face from a file is described here: a style name, Bold and Italic.
/// The plain faces of a family are said with Bold and Italic alone.
pub fn settings_of(found: &FaceName, faux_bold: bool, faux_italic: bool) -> (String, bool, bool) {
    let (bold, italic) = (found.bold() || faux_bold, found.italic || faux_italic);
    let plain = face(&found.family, "", bold, italic).is_some_and(|c| {
        c.face == *found && (c.faux_bold, c.faux_italic) == (faux_bold, faux_italic)
    });
    if plain {
        (String::new(), bold, italic)
    } else {
        (found.style.clone(), faux_bold, faux_italic)
    }
}

/// The families this text names that are not installed.
pub fn missing(spec: &TextSpec) -> Vec<String> {
    let runs = spec.runs.iter().filter_map(|r| r.style.family.as_deref());
    let mut out: Vec<String> = Vec::new();
    for family in std::iter::once(spec.family.as_str()).chain(runs) {
        let known = family.is_empty() || has_family(family) || out.iter().any(|o| o == family);
        if !known {
            out.push(family.to_owned());
        }
    }
    out
}

/// Whether the family is installed.
pub fn has_family(family: &str) -> bool {
    let table = TABLE.read().unwrap_or_else(PoisonError::into_inner);
    table.iter().any(|f| f.family == family)
}
