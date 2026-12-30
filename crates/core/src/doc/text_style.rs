//! Character and paragraph settings of text layers, and the style runs that
//! carry them. Lengths are counted in characters (not bytes), the same way
//! Photoshop's text engine counts them, so that runs map straight onto PSD.

use std::ops::Range;

use serde::{Deserialize, Serialize};

use super::spec::TextAlign;
use crate::color::Rgba8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Caps {
    #[default]
    Normal,
    All,
    /// Lower case letters drawn as smaller capitals (synthesised).
    Small,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Script {
    #[default]
    Normal,
    Super,
    Sub,
}

/// Where the space between two letters comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AutoKern {
    /// The kerning pairs in the font.
    #[default]
    Metrics,
    /// The shapes of the letters (basic).
    Optical,
    /// Only the number given.
    Off,
}

/// Settings for a stretch of text. `None` leaves the layer's own setting.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CharStyle {
    pub family: Option<String>,
    /// The style of the family; empty is the regular one.
    pub face: Option<String>,
    pub size: Option<f32>,
    pub color: Option<Rgba8>,
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    /// Thousandths of an em after every character.
    pub tracking: Option<f32>,
    /// Thousandths of an em of extra space before the first character.
    pub kerning: Option<f32>,
    pub auto_kern: Option<AutoKern>,
    /// Pixels from the line above; 0 is automatic (the layer's spacing).
    pub leading: Option<f32>,
    /// Pixels the text is raised by (negative lowers it).
    pub baseline: Option<f32>,
    /// 1.0 is 100 %.
    pub h_scale: Option<f32>,
    pub v_scale: Option<f32>,
    pub caps: Option<Caps>,
    pub script: Option<Script>,
    pub underline: Option<bool>,
    pub strike: Option<bool>,
    /// OpenType feature tags; a leading `-` switches the feature off.
    pub features: Option<Vec<String>>,
}

impl CharStyle {
    /// Copies every setting that `patch` has.
    pub fn merge(&mut self, patch: &CharStyle) {
        macro_rules! take {
            ($($f:ident),+) => { $(if patch.$f.is_some() { self.$f = patch.$f.clone(); })+ };
        }
        take!(
            family, face, size, color, bold, italic, tracking, kerning, auto_kern, leading,
            baseline, h_scale, v_scale, caps, script, underline, strike, features
        );
    }

    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StyleRun {
    /// Characters covered.
    pub len: usize,
    pub style: CharStyle,
}

/// Settings of one paragraph (text between line breaks).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ParaStyle {
    /// `None` takes the layer's alignment.
    pub align: Option<TextAlign>,
    pub indent_first: f32,
    pub indent_left: f32,
    pub indent_right: f32,
    pub space_before: f32,
    pub space_after: f32,
    /// Lines end where the whole paragraph looks most even (Every-line
    /// Composer), instead of where each is full.
    pub every_line: bool,
    /// Long words may be split at the end of a line.
    pub hyphenate: bool,
}

/// Puts a run boundary `at` characters from the start and returns the index
/// of the run that begins there (`runs.len()` at the very end).
fn cut(runs: &mut Vec<StyleRun>, at: usize) -> usize {
    let mut start = 0;
    for i in 0..runs.len() {
        if start == at {
            return i;
        }
        let end = start + runs[i].len;
        if at < end {
            let style = runs[i].style.clone();
            runs[i].len = at - start;
            runs.insert(
                i + 1,
                StyleRun {
                    len: end - at,
                    style,
                },
            );
            return i + 1;
        }
        start = end;
    }
    runs.len()
}

/// Drops empty runs and joins neighbours that say the same thing.
pub fn tidy(runs: &mut Vec<StyleRun>) {
    runs.retain(|r| r.len > 0);
    let mut out: Vec<StyleRun> = Vec::with_capacity(runs.len());
    for run in runs.drain(..) {
        match out.last_mut() {
            Some(last) if last.style == run.style => last.len += run.len,
            _ => out.push(run),
        }
    }
    if out.len() == 1 && out[0].style.is_empty() {
        out.clear();
    }
    *runs = out;
}

/// Makes the runs cover exactly `total` characters (or none, when they are
/// all plain).
pub fn fit(runs: &mut Vec<StyleRun>, total: usize) {
    let have: usize = runs.iter().map(|r| r.len).sum();
    if runs.is_empty() || have == total {
        return;
    }
    if have < total {
        runs.push(StyleRun {
            len: total - have,
            style: CharStyle::default(),
        });
    } else {
        let mut keep = total;
        for run in runs.iter_mut() {
            run.len = run.len.min(keep);
            keep -= run.len;
        }
    }
    tidy(runs);
}

/// Applies `patch` to the characters in `range`.
pub fn paint(runs: &mut Vec<StyleRun>, total: usize, range: Range<usize>, patch: &CharStyle) {
    if range.start >= range.end || patch.is_empty() {
        return;
    }
    if runs.is_empty() {
        runs.push(StyleRun {
            len: total,
            style: CharStyle::default(),
        });
    }
    fit(runs, total);
    let first = cut(runs, range.start);
    let last = cut(runs, range.end.min(total));
    for run in &mut runs[first..last] {
        run.style.merge(patch);
    }
    tidy(runs);
}

/// The settings of the run holding character `index` (plain past the end).
pub fn style_at(runs: &[StyleRun], index: usize) -> CharStyle {
    let mut start = 0;
    for run in runs {
        if index < start + run.len {
            return run.style.clone();
        }
        start += run.len;
    }
    CharStyle::default()
}

/// Makes room for `count` characters at `at`, in the style of the character
/// before them (or the first one when they start the text).
pub fn insert(runs: &mut [StyleRun], at: usize, count: usize) {
    let mut start = 0;
    let last = runs.len().saturating_sub(1);
    for (i, run) in runs.iter_mut().enumerate() {
        if at <= start + run.len || i == last {
            run.len += count;
            return;
        }
        start += run.len;
    }
}

pub fn remove(runs: &mut Vec<StyleRun>, range: Range<usize>) {
    let mut start = 0;
    for run in runs.iter_mut() {
        let end = start + run.len;
        let cut = range.end.min(end).saturating_sub(range.start.max(start));
        run.len -= cut;
        start = end;
    }
    tidy(runs);
}
