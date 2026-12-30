//! Choosing where the lines of a paragraph end.
//!
//! The Every-line Composer weighs all ways to break the paragraph and takes
//! the one whose lines leave the least empty: each line counts with the
//! square of the width it leaves. That breaks all twelve paragraphs of the
//! reference files where Photoshop breaks them; the rule of Knuth and Plass,
//! which goes by the width of each space, does not.

use std::ops::Range;

use super::lines::{Item, break_lines, ink_end};

/// How much of its width a space may give up where text is justified.
const SHRINK: f32 = 0.2;
/// Widths are rounded a little differently in every program.
const NEARLY: f32 = 0.1;
/// Splitting a word counts like leaving this share of a line empty.
const SPLIT: f32 = 0.1;
/// Text that is not justified keeps its words whole if that leaves no more
/// than this empty, in pixels.
const ZONE: f32 = 36.0;

/// The glyphs of one line, and whether a word is split after them.
#[derive(Clone, Debug, PartialEq)]
pub struct Cut {
    pub glyphs: Range<usize>,
    pub hyphen: bool,
}

/// How the paragraph is set.
#[derive(Default)]
pub struct How {
    pub every_line: bool,
    pub justified: bool,
    /// The last line is as wide as the others.
    pub last_too: bool,
    /// Glyphs a word may be split before, with the width of the hyphen.
    pub splits: Vec<(usize, f32)>,
}

struct Paragraph<'a> {
    items: &'a [Item],
    cum: &'a [f32],
    how: &'a How,
}

/// A place where a line may end.
#[derive(Clone, Copy)]
struct Place {
    at: usize,
    hyphen: Option<f32>,
}

impl Paragraph<'_> {
    fn places(&self) -> Vec<Place> {
        let end = self.items.len();
        let words = (1..end)
            .filter(|&i| self.items[i - 1].breakable && !self.items[i].space)
            .map(|at| Place { at, hyphen: None });
        let splits = self.how.splits.iter().map(|&(at, w)| Place {
            at,
            hyphen: Some(w),
        });
        let mut all: Vec<Place> = words.chain(splits).collect();
        all.sort_by_key(|p| (p.at, p.hyphen.is_some()));
        all.dedup_by_key(|p| p.at);
        all.push(Place {
            at: end,
            hyphen: None,
        });
        all
    }

    /// How bad a line from glyph `from` to `to` is in `room`; `None` if it
    /// does not fit.
    fn cost(&self, from: usize, to: Place, room: f32) -> Option<f32> {
        let end = ink_end(self.items, &(from..to.at));
        let ink = self.cum[end] - self.cum[from] + to.hyphen.unwrap_or(0.0);
        let spaces = self.items[from..end].iter().filter(|i| i.space);
        let spaces: f32 = spaces.map(|i| i.pre + i.advance).sum();
        let empty = room - ink;
        let give = if self.how.justified {
            spaces * SHRINK
        } else {
            0.0
        };
        if empty < -give - NEARLY {
            return None;
        }
        if to.at == self.items.len() && !self.how.last_too && empty >= 0.0 {
            return Some(0.0);
        }
        let split = if to.hyphen.is_some() { SPLIT } else { 0.0 };
        Some((empty / room).powi(2) + split.powi(2))
    }

    /// `None` if a word is wider than a line.
    fn every_line(&self, room: &impl Fn(usize) -> f32) -> Option<Vec<Cut>> {
        let places = self.places();
        // The cost to get to each place and the one before it.
        let mut best: Vec<Option<(f32, Option<usize>)>> = Vec::new();
        let mut near = 0;
        for (j, &to) in places.iter().enumerate() {
            let first = self.cost(0, to, room(0)).map(|c| (c, None));
            let mut found = first;
            for i in (near..j).rev() {
                let Some((so_far, _)) = best[i] else {
                    continue;
                };
                let Some(c) = self.cost(places[i].at, to, room(1)) else {
                    // Lines from places before it are even longer.
                    near = i;
                    break;
                };
                if found.is_none_or(|(least, _)| so_far + c < least) {
                    found = Some((so_far + c, Some(i)));
                }
            }
            best.push(found);
        }
        let mut lines = Vec::new();
        let mut at = Some(places.len() - 1);
        while let Some(j) = at {
            let (_, before) = best[j]?;
            lines.push(Cut {
                glyphs: before.map_or(0, |i| places[i].at)..places[j].at,
                hyphen: places[j].hyphen.is_some(),
            });
            at = before;
        }
        lines.reverse();
        Some(lines)
    }

    /// Each line as long as it can be.
    fn single_line(&self, room: &impl Fn(usize) -> Option<f32>) -> Vec<Cut> {
        let mut out: Vec<Cut> = Vec::new();
        let mut from = 0;
        while from < self.items.len() || out.is_empty() {
            let (items, cum) = (&self.items[from..], &self.cum[from..]);
            let number = out.len();
            let next = break_lines(items, cum, |k| room(number + k));
            let Some(line) = next.into_iter().next() else {
                break;
            };
            let whole = from + line.end;
            let split = room(number).and_then(|w| self.split(from, whole, w));
            out.push(Cut {
                glyphs: from..split.unwrap_or(whole),
                hyphen: split.is_some(),
            });
            from = split.unwrap_or(whole);
        }
        out
    }

    /// Where to split the word after a line that would end at `whole`.
    fn split(&self, from: usize, whole: usize, room: f32) -> Option<usize> {
        if whole >= self.items.len() {
            return None;
        }
        let wide = |to: usize| self.cum[ink_end(self.items, &(from..to))] - self.cum[from];
        if !self.how.justified && room - wide(whole) <= ZONE {
            return None;
        }
        let fits = |&&(at, hyphen): &&(usize, f32)| at > whole && wide(at) + hyphen <= room;
        self.how.splits.iter().rfind(fits).map(|s| s.0)
    }
}

/// The lines of a paragraph. `room(line)` is the width there is for line
/// number `line`, or `None` when text does not wrap.
pub fn lines(
    items: &[Item],
    cum: &[f32],
    how: &How,
    room: impl Fn(usize) -> Option<f32>,
) -> Vec<Cut> {
    let paragraph = Paragraph { items, cum, how };
    let wrapped = room(0)
        .zip(room(1))
        .filter(|_| how.every_line && !items.is_empty());
    let evenly = wrapped.and_then(|(first, rest)| {
        paragraph.every_line(&|line| if line == 0 { first } else { rest })
    });
    evenly.unwrap_or_else(|| paragraph.single_line(&room))
}

#[cfg(test)]
mod tests {
    use super::super::lines::cumulative;
    use super::*;

    fn items(text: &str) -> Vec<Item> {
        let item = |c: char| Item {
            space: c == ' ',
            breakable: c == ' ',
            pre: 0.0,
            advance: 10.0,
        };
        text.chars().map(item).collect()
    }

    fn set(text: &str, wide: f32, how: &How) -> Vec<String> {
        let (items, chars) = (items(text), text.chars().collect::<Vec<_>>());
        let cuts = lines(&items, &cumulative(&items), how, |_| Some(wide));
        let line = |c: &Cut| {
            let text: String = chars[c.glyphs.clone()].iter().collect();
            text.trim_end().to_owned() + if c.hyphen { "-" } else { "" }
        };
        cuts.iter().map(line).collect()
    }

    #[test]
    fn every_line_gives_up_a_word_for_an_even_paragraph() {
        let text = "aaa bb cc ddddd";
        let plain = How::default();
        assert_eq!(set(text, 60.0, &plain), ["aaa bb", "cc", "ddddd"]);
        let every = How {
            every_line: true,
            ..How::default()
        };
        assert_eq!(set(text, 60.0, &every), ["aaa", "bb cc", "ddddd"]);
    }

    #[test]
    fn a_word_is_split_where_it_may_be() {
        let how = |every_line| How {
            every_line,
            justified: true,
            splits: vec![(6, 10.0)],
            ..How::default()
        };
        for every in [false, true] {
            assert_eq!(
                set("aaa bbbbbb c", 80.0, &how(every)),
                ["aaa bb-", "bbbb c"]
            );
        }
    }

    #[test]
    fn a_word_that_is_too_long_is_cut() {
        let how = How {
            every_line: true,
            ..How::default()
        };
        assert_eq!(set("aaaaaaa b", 50.0, &how), ["aaaaa", "aa b"]);
    }
}
