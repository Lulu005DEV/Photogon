//! Finding characters from positions and positions from characters, for
//! editing text on the canvas. Positions are in layout space (the first
//! baseline at y = 0); callers map them through the layer's transform.

use super::layout::{Layout, Line};
use crate::doc::TextSpec;

/// A rectangle in layout space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

impl Layout {
    /// The line holding character `index`. A break between two wrapped lines
    /// belongs to the second; the end of a paragraph to its last line.
    pub fn line_of(&self, index: usize) -> usize {
        for (k, line) in self.lines.iter().enumerate() {
            let next_starts_here = self
                .lines
                .get(k + 1)
                .is_some_and(|n| n.chars.start == index);
            if index < line.chars.end || (index == line.chars.end && !next_starts_here) {
                return k;
            }
        }
        self.lines.len().saturating_sub(1)
    }

    /// Where the caret sits before character `index`, as `(line, position
    /// along the line)`. The position is x for horizontal text and y for
    /// vertical text.
    pub fn caret(&self, index: usize) -> Option<(usize, f32)> {
        let k = self.line_of(index);
        let line = self.lines.get(k)?;
        let at = index.clamp(line.chars.start, line.chars.end) - line.chars.start;
        Some((k, line.carets.get(at).copied().unwrap_or(line.x0)))
    }

    /// The first and last caret positions a click may land on in a line: a
    /// wrapped line does not offer the spot after its last space.
    fn reach(&self, k: usize) -> (usize, usize) {
        let line = &self.lines[k];
        let wrapped = self
            .lines
            .get(k + 1)
            .is_some_and(|n| n.chars.start == line.chars.end);
        let end = if wrapped {
            line.chars.end.saturating_sub(1).max(line.chars.start)
        } else {
            line.chars.end
        };
        (line.chars.start, end)
    }

    fn nearest_in_line(&self, k: usize, pos: f32) -> usize {
        let line = &self.lines[k];
        let (first, last) = self.reach(k);
        (first..=last)
            .min_by(|&a, &b| {
                let (da, db) = (
                    (line.carets[a - line.chars.start] - pos).abs(),
                    (line.carets[b - line.chars.start] - pos).abs(),
                );
                da.total_cmp(&db)
            })
            .unwrap_or(first)
    }

    /// The character boundary nearest to the point.
    pub fn index_at(&self, x: f32, y: f32) -> usize {
        if self.lines.is_empty() {
            return 0;
        }
        let (across, along) = if self.vertical { (x, y) } else { (y, x) };
        let gap = |l: &Line| {
            // `top`/`bottom` hold the range across the line in both directions.
            if across < l.top {
                l.top - across
            } else if across > l.bottom {
                across - l.bottom
            } else {
                0.0
            }
        };
        let k = (0..self.lines.len())
            .min_by(|&a, &b| gap(&self.lines[a]).total_cmp(&gap(&self.lines[b])))
            .unwrap_or(0);
        self.nearest_in_line(k, along)
    }

    /// The character boundary one line up or down, near `goal` along the
    /// line. Past the first or last line it goes to the start or end.
    pub fn step_line(&self, index: usize, down: bool, goal: f32, total: usize) -> usize {
        let k = self.line_of(index);
        let target = if down { k + 1 } else { k.wrapping_sub(1) };
        match self.lines.get(target) {
            Some(_) => self.nearest_in_line(target, goal),
            None if down => total,
            None => 0,
        }
    }

    /// The first and last character boundary of the line holding `index`.
    pub fn line_span(&self, index: usize) -> (usize, usize) {
        let k = self.line_of(index);
        if self.lines.is_empty() {
            (0, 0)
        } else {
            self.reach(k)
        }
    }

    /// Whether some of the text does not fit in its paragraph box.
    pub fn overflows(&self) -> bool {
        self.lines.last().is_some_and(|l| l.hidden)
    }

    /// The paragraph box, or the box around point text.
    pub fn frame(&self, spec: &TextSpec) -> Area {
        match (spec.box_width, spec.text_box()) {
            (Some(w), Some([y0, y1])) => Area {
                x0: 0.0,
                y0,
                x1: w,
                y1,
            },
            _ => self.area(spec.box_width),
        }
    }

    /// The box around the text. A paragraph box has the width it was given.
    pub fn area(&self, box_width: Option<f32>) -> Area {
        let mut a = Area {
            x0: f32::MAX,
            y0: f32::MAX,
            x1: f32::MIN,
            y1: f32::MIN,
        };
        for l in &self.lines {
            let (x0, x1, y0, y1) = if self.vertical {
                (l.top, l.bottom, l.x0, l.x1)
            } else {
                (l.x0, l.x1, l.top, l.bottom)
            };
            a = Area {
                x0: a.x0.min(x0),
                y0: a.y0.min(y0),
                x1: a.x1.max(x1),
                y1: a.y1.max(y1),
            };
        }
        if self.lines.is_empty() {
            return Area {
                x0: 0.0,
                y0: 0.0,
                x1: 0.0,
                y1: 0.0,
            };
        }
        if let (Some(w), false) = (box_width, self.vertical) {
            a.x0 = a.x0.min(0.0);
            a.x1 = a.x1.max(w);
        }
        a
    }
}
