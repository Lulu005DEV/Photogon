//! Arrowheads: the filled heads of a line and how much shorter they make it.

use tiny_skia::{Path, PathBuilder};

use crate::doc::Arrowheads;

type P = (f32, f32);

/// A line with heads, taken apart: the shaft and the outline of the heads.
pub struct Parts {
    pub shaft: Option<Path>,
    pub heads: Option<Path>,
}

/// One head with its tip at `tip`, pointing along the unit vector `d`.
fn head(b: &mut PathBuilder, tip: P, d: P, length: f32, half: f32, concavity: f32) {
    let back = (tip.0 - d.0 * length, tip.1 - d.1 * length);
    let notch = length * (1.0 - concavity.clamp(-0.5, 0.5));
    b.move_to(tip.0, tip.1);
    b.line_to(back.0 - d.1 * half, back.1 + d.0 * half);
    b.line_to(tip.0 - d.0 * notch, tip.1 - d.1 * notch);
    b.line_to(back.0 + d.1 * half, back.1 - d.0 * half);
    b.close();
}

/// The parts of a line from (0, 0) to (w, h) drawn `weight` thick.
pub fn parts(heads: &Arrowheads, w: f32, h: f32, weight: f32) -> Parts {
    let long = w.hypot(h).max(1e-3);
    let d = (w / long, h / long);
    let ends = f32::from(u8::from(heads.start) + u8::from(heads.end));
    // Heads never grow past the line they sit on.
    let length = (weight * heads.length).min(long / ends.max(1.0));
    let half = weight * heads.width / 2.0;
    let mut b = PathBuilder::new();
    if heads.start {
        head(
            &mut b,
            (0.0, 0.0),
            (-d.0, -d.1),
            length,
            half,
            heads.concavity,
        );
    }
    if heads.end {
        head(&mut b, (w, h), d, length, half, heads.concavity);
    }
    // The shaft ends inside the head, so no gap shows between them.
    let cut = length * (1.0 - heads.concavity.max(0.0)) * 0.9;
    let from = if heads.start { cut } else { 0.0 };
    let to = if heads.end { long - cut } else { long };
    let mut line = PathBuilder::new();
    if to > from {
        line.move_to(d.0 * from, d.1 * from);
        line.line_to(d.0 * to, d.1 * to);
    }
    Parts {
        shaft: line.finish(),
        heads: b.finish(),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_head_sits_on_its_end_and_shortens_the_line() {
        let heads = Arrowheads {
            end: true,
            ..Arrowheads::default()
        };
        let p = parts(&heads, 200.0, 0.0, 4.0);
        let h = p.heads.unwrap().bounds();
        assert_eq!((h.left(), h.right()), (160.0, 200.0));
        assert_eq!(h.height(), 20.0);
        let s = p.shaft.unwrap().bounds();
        assert_eq!((s.left(), s.right()), (0.0, 164.0));
    }

    #[test]
    fn two_heads_share_a_short_line() {
        let heads = Arrowheads {
            start: true,
            end: true,
            ..Arrowheads::default()
        };
        let p = parts(&heads, 20.0, 0.0, 10.0);
        assert_eq!(p.heads.unwrap().bounds().width(), 20.0);
    }
}
