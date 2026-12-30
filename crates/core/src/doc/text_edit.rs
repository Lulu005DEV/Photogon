//! Editing the text of a layer while its style runs and paragraph settings
//! stay attached to the right characters.

use std::ops::Range;

use super::spec::TextSpec;
use super::text_style::{CharStyle, ParaStyle, fit, insert, paint, remove, style_at};

impl TextSpec {
    /// Top and bottom of the paragraph box, if it has a height of its own.
    pub fn text_box(&self) -> Option<[f32; 2]> {
        self.box_span
            .filter(|_| self.box_width.is_some() && !self.vertical && self.on_path.is_none())
    }

    /// Turns point text into a paragraph box as tall as its text.
    pub fn make_box(&mut self) {
        self.box_width = Some((self.size * 12.0).max(120.0));
    }

    /// Turns a paragraph box into point text.
    pub fn drop_box(&mut self) {
        (self.box_width, self.box_span) = (None, None);
    }

    pub fn char_count(&self) -> usize {
        self.text.chars().count()
    }

    fn byte_at(&self, chars: usize) -> usize {
        let at = self.text.char_indices().nth(chars);
        at.map_or(self.text.len(), |(b, _)| b)
    }

    /// Number of paragraphs: one more than the line breaks.
    pub fn paragraph_count(&self) -> usize {
        self.text.matches('\n').count() + 1
    }

    /// The paragraph holding character `index`.
    pub fn paragraph_at(&self, index: usize) -> usize {
        self.text.chars().take(index).filter(|&c| c == '\n').count()
    }

    /// The characters of paragraph `n`, without its line break.
    pub fn paragraph_range(&self, n: usize) -> Range<usize> {
        let mut start = 0;
        let mut at = 0;
        for (i, c) in self.text.chars().enumerate() {
            if c == '\n' {
                if at == n {
                    return start..i;
                }
                at += 1;
                start = i + 1;
            }
        }
        start..self.char_count()
    }

    pub fn para_style(&self, n: usize) -> ParaStyle {
        self.paras.get(n).copied().unwrap_or_default()
    }

    /// Changes paragraph `n`, adding default paragraphs before it if needed.
    pub fn set_para(&mut self, n: usize, change: impl FnOnce(&mut ParaStyle)) {
        let count = self.paragraph_count();
        if self.paras.len() < count {
            self.paras.resize(count, ParaStyle::default());
        }
        if let Some(p) = self.paras.get_mut(n) {
            change(p);
        }
        while self.paras.last() == Some(&ParaStyle::default()) {
            self.paras.pop();
        }
    }

    /// Replaces the characters in `range` with `with`. New text takes the
    /// style of the first character it replaces, or of the character before
    /// it when nothing is replaced.
    pub fn replace(&mut self, range: Range<usize>, with: &str) {
        let total = self.char_count();
        let start = range.start.min(total);
        let end = range.end.clamp(start, total);
        fit(&mut self.runs, total);
        let (from, to) = (self.byte_at(start), self.byte_at(end));
        let removed = self.text[from..to].matches('\n').count();
        let added = with.matches('\n').count();
        let para = self.paragraph_at(start);
        if !self.paras.is_empty() {
            self.paras
                .resize(self.paragraph_count(), ParaStyle::default());
            let gone = (para + 1 + removed).min(self.paras.len());
            self.paras.drain((para + 1).min(gone)..gone);
            let kept = self.paras.get(para).copied().unwrap_or_default();
            for _ in 0..added {
                self.paras.insert(para + 1, kept);
            }
        }
        let count = with.chars().count();
        if end > start && count > 0 {
            // Keep the first replaced character's place, so its style carries.
            remove(&mut self.runs, start + 1..end);
            insert(&mut self.runs, start + 1, count - 1);
        } else {
            remove(&mut self.runs, start..end);
            insert(&mut self.runs, start, count);
        }
        self.text.replace_range(from..to, with);
        let after = self.char_count();
        fit(&mut self.runs, after);
        while self.paras.last() == Some(&ParaStyle::default()) {
            self.paras.pop();
        }
    }

    /// Applies character settings to `range`.
    pub fn style_range(&mut self, range: Range<usize>, patch: &CharStyle) {
        let total = self.char_count();
        paint(&mut self.runs, total, range, patch);
    }

    /// The settings that apply to the character at `index`.
    pub fn style_at(&self, index: usize) -> CharStyle {
        style_at(&self.runs, index)
    }
}

/// Whether a character counts as part of a word.
fn word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '\''
}

impl TextSpec {
    fn chars_vec(&self) -> Vec<char> {
        self.text.chars().collect()
    }

    /// The word around (or next to) the character boundary `index`.
    pub fn word_at(&self, index: usize) -> Range<usize> {
        let chars = self.chars_vec();
        let index = index.min(chars.len());
        let class = |i: usize| chars.get(i).map(|&c| word_char(c));
        let before = index.checked_sub(1);
        // A word beside the boundary wins over the space next to it.
        let pivot = if class(index) == Some(true) {
            Some(index)
        } else if before.and_then(class) == Some(true) {
            before
        } else if class(index).is_some() {
            Some(index)
        } else {
            before
        };
        let Some(pivot) = pivot else {
            return index..index;
        };
        let word = class(pivot).unwrap_or(false);
        let mut start = if class(index) == Some(word) {
            index
        } else {
            index - 1
        };
        let mut end = start + 1;
        while start > 0 && class(start - 1) == Some(word) {
            start -= 1;
        }
        while class(end) == Some(word) {
            end += 1;
        }
        start..end
    }

    /// The boundary a Ctrl+arrow reaches from `index`.
    pub fn word_step(&self, index: usize, forward: bool) -> usize {
        let chars = self.chars_vec();
        let mut i = index.min(chars.len());
        if forward {
            while i < chars.len() && !word_char(chars[i]) && chars[i] != '\n' {
                i += 1;
            }
            while i < chars.len() && word_char(chars[i]) {
                i += 1;
            }
        } else {
            while i > 0 && !word_char(chars[i - 1]) && chars[i - 1] != '\n' {
                i -= 1;
            }
            while i > 0 && word_char(chars[i - 1]) {
                i -= 1;
            }
        }
        i
    }
}
