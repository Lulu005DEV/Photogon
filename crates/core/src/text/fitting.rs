//! Text that finds its own size: along a line, or in a paragraph box.

use super::FontLibrary;
use super::path::Measure;
use crate::doc::TextSpec;

/// The space between the end of the text and its beginning on a closed
/// line, in ems.
const REST: f32 = 0.3;
/// How far text in a box may grow or shrink at once.
const SIZES: (f32, f32) = (1.0, 3000.0);

impl FontLibrary {
    /// Gives text that sizes itself its size. Nothing happens to other text.
    pub fn fit(&mut self, spec: &mut TextSpec) {
        if spec.text.trim().is_empty() {
            return;
        }
        if spec.dynamic().is_some() {
            self.fit_line(spec);
        } else if spec.fits_box() {
            self.fit_box(spec);
        }
    }

    /// The straight length of the text, whatever it runs along.
    pub fn straight_width(&mut self, spec: &TextSpec) -> f32 {
        let lines = self.layout(spec).lines;
        lines.iter().map(|l| l.x1 - l.x0).fold(0.0, f32::max)
    }

    fn fit_line(&mut self, spec: &mut TextSpec) {
        let Some(path) = &spec.on_path else {
            return;
        };
        let (Some(line), Some(d)) = (Measure::new(path), path.dynamic) else {
            return;
        };
        let part = (d.span[1] - d.span[0]).clamp(0.01, 1.0);
        let room = line.total() as f32 * part;
        // All the way round, the last letter must not touch the first.
        let rest = if line.closed() && part > 0.97 {
            REST
        } else {
            0.0
        };
        // Spacing given in pixels keeps this from being exact at once.
        for _ in 0..3 {
            let width = self.straight_width(spec) + rest * spec.size;
            if width <= 0.0 || (width - room).abs() < room * 1e-4 {
                break;
            }
            spec.scale_sizes(room / width);
        }
    }

    fn fit_box(&mut self, spec: &mut TextSpec) {
        let start = spec.clone();
        let fits = |fonts: &mut Self, size: f32| {
            let mut s = start.clone();
            s.scale_sizes(size / start.size);
            let layout = fonts.layout(&s);
            let wide = s.box_width.unwrap_or(f32::MAX);
            // A word that is wider than the box would be broken apart.
            let whole = layout.lines.windows(2).all(|l| {
                let end = l[0].chars.end;
                let around: Vec<char> =
                    s.text.chars().skip(end.saturating_sub(1)).take(2).collect();
                !matches!(around[..], [a, b] if a.is_alphanumeric() && b.is_alphanumeric())
            });
            let ok =
                !layout.overflows() && whole && layout.lines.iter().all(|l| l.x1 <= wide + 0.5);
            (ok, s)
        };
        let (mut low, mut high) = SIZES;
        if let Some([y0, y1]) = start.text_box() {
            high = high.min((y1 - y0).max(2.0) * 1.5);
        }
        let mut best = None;
        for _ in 0..14 {
            let size = (low * high).sqrt();
            let (ok, s) = fits(self, size);
            if ok {
                low = size;
                best = Some(s);
            } else {
                high = size;
            }
            if high / low < 1.002 {
                break;
            }
        }
        if let Some(best) = best {
            *spec = best;
        }
    }
}
