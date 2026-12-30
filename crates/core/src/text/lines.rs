//! Breaking a shaped paragraph into lines.

use std::ops::Range;

/// One shaped glyph, as far as line breaking is concerned.
pub struct Item {
    /// Only white space: it hangs at the end of a line instead of wrapping.
    pub space: bool,
    /// A line may end after this glyph.
    pub breakable: bool,
    /// Extra space before the glyph (kerning).
    pub pre: f32,
    pub advance: f32,
}

/// Running widths: `cum[i]` is the width of everything before glyph `i`.
pub fn cumulative(items: &[Item]) -> Vec<f32> {
    let mut cum = Vec::with_capacity(items.len() + 1);
    let mut at = 0.0;
    cum.push(at);
    for item in items {
        at += item.pre + item.advance;
        cum.push(at);
    }
    cum
}

/// Index just past the last glyph in `range` that is not white space.
pub fn ink_end(items: &[Item], range: &Range<usize>) -> usize {
    (range.clone())
        .rev()
        .find(|&i| !items[i].space)
        .map_or(range.start, |i| i + 1)
}

/// Greedy line breaking. `room(line)` is the width available to line number
/// `line`, or `None` when text does not wrap.
pub fn break_lines(
    items: &[Item],
    cum: &[f32],
    room: impl Fn(usize) -> Option<f32>,
) -> Vec<Range<usize>> {
    let mut lines = Vec::new();
    let (mut start, mut last_break) = (0, None);
    let mut i = 0;
    while i < items.len() {
        let width = room(lines.len());
        let ink = cum[i + 1] - cum[start];
        if let Some(w) = width
            && !items[i].space
            && i > start
            && ink > w + 0.01
        {
            let cut = last_break.filter(|&b| b > start && b <= i).unwrap_or(i);
            lines.push(start..cut);
            (start, last_break, i) = (cut, None, cut);
            continue;
        }
        if items[i].breakable {
            last_break = Some(i + 1);
        }
        i += 1;
    }
    lines.push(start..items.len());
    lines
}

/// Whether a character allows a break on either side of it (ideographs and
/// kana have no spaces between words).
pub fn is_wide(c: char) -> bool {
    matches!(c as u32, 0x3040..=0x30FF | 0x3400..=0x9FFF | 0xAC00..=0xD7AF | 0xFF00..=0xFFEF)
}
