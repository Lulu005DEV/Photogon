//! Find and replace across the text layers of a document.

use std::ops::Range;

use super::FontLibrary;
use crate::doc::{Document, LayerId, LayerKind, TextSpec};
use crate::transform::refresh;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Options {
    pub match_case: bool,
    pub whole_word: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    pub layer: LayerId,
    /// Characters of the layer's text.
    pub range: Range<usize>,
}

fn same(a: char, b: char, case: bool) -> bool {
    a == b || (!case && a.to_lowercase().eq(b.to_lowercase()))
}

fn word_edge(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Where `query` occurs in `text`, as character ranges, never overlapping.
pub fn find_in(text: &str, query: &str, o: Options) -> Vec<Range<usize>> {
    let hay: Vec<char> = text.chars().collect();
    let needle: Vec<char> = query.chars().collect();
    let mut out = Vec::new();
    if needle.is_empty() || needle.len() > hay.len() {
        return out;
    }
    let mut i = 0;
    while i + needle.len() <= hay.len() {
        let hit = needle
            .iter()
            .enumerate()
            .all(|(k, &n)| same(hay[i + k], n, o.match_case));
        let end = i + needle.len();
        let whole = !o.whole_word
            || ((i == 0 || !word_edge(hay[i - 1])) && (end == hay.len() || !word_edge(hay[end])));
        if hit && whole {
            out.push(i..end);
            i = end;
        } else {
            i += 1;
        }
    }
    out
}

fn text_of(doc: &Document, id: LayerId) -> Option<&TextSpec> {
    match &doc.layer(id)?.props.kind {
        LayerKind::Text(spec) => Some(spec),
        _ => None,
    }
}

/// Every match in every text layer, top layer first.
pub fn find(doc: &Document, query: &str, o: Options) -> Vec<Hit> {
    let ids: Vec<LayerId> = doc.layers().map(|l| l.id).collect();
    let mut hits = Vec::new();
    for id in ids {
        if let Some(spec) = text_of(doc, id) {
            hits.extend(
                find_in(&spec.text, query, o)
                    .into_iter()
                    .map(|range| Hit { layer: id, range }),
            );
        }
    }
    hits
}

/// Replaces one match. Matches later in the same layer shift by the change
/// in length, so callers search again after each replacement.
pub fn replace_hit(doc: &mut Document, hit: &Hit, with: &str, fonts: &mut FontLibrary) -> bool {
    let locked = doc.layer(hit.layer).is_none_or(|l| l.props.locks.pixels);
    if locked {
        return false;
    }
    let Some(layer) = doc.layer_mut(hit.layer) else {
        return false;
    };
    let LayerKind::Text(spec) = &mut layer.props.kind else {
        return false;
    };
    spec.replace(hit.range.clone(), with);
    refresh(doc, hit.layer, fonts);
    true
}

/// Replaces every match; the number of replacements. Layers whose pixels are
/// locked are skipped.
pub fn replace_all(
    doc: &mut Document,
    query: &str,
    with: &str,
    o: Options,
    fonts: &mut FontLibrary,
) -> usize {
    let mut done = 0;
    let ids: Vec<LayerId> = doc.layers().map(|l| l.id).collect();
    for id in ids {
        let Some(spec) = text_of(doc, id) else {
            continue;
        };
        let mut hits = find_in(&spec.text, query, o);
        // Last first, so the earlier ranges stay right.
        hits.reverse();
        let mut changed = false;
        for range in hits {
            let hit = Hit { layer: id, range };
            let locked = doc.layer(id).is_none_or(|l| l.props.locks.pixels);
            if locked {
                break;
            }
            if let Some(LayerKind::Text(spec)) = doc.layer_mut(id).map(|l| &mut l.props.kind) {
                spec.replace(hit.range, with);
                changed = true;
                done += 1;
            }
        }
        if changed {
            refresh(doc, id, fonts);
        }
    }
    done
}
