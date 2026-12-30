//! The difference between two pictures, and the grade it earns.

use rayon::prelude::*;

use photogon_core::tile::InkPx;

use crate::look::Kind;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Grade {
    /// Under 1 on average, and under 2 at 99% of the pixels.
    Matched,
    /// Under 3 on average.
    Close,
    Different,
}

impl Grade {
    pub const ALL: [Self; 3] = [Self::Matched, Self::Close, Self::Different];

    pub fn name(self) -> &'static str {
        match self {
            Self::Matched => "matched",
            Self::Close => "close",
            Self::Different => "different",
        }
    }

    pub fn by_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|g| g.name() == name)
    }
}

pub struct Measure {
    pub average: f64,
    pub largest: f64,
    /// Percent of the pixels that are 2 or more apart.
    pub off: f64,
    /// Each pixel's difference.
    pub map: Vec<f32>,
}

impl Measure {
    /// Compares Photoshop's picture with Photogon's, both with their
    /// transparency; `theirs` is over white already if `mixed`. Where only one
    /// of them is see-through, each percent counts like one of lightness.
    pub fn new(kind: Kind, theirs: &[InkPx], mine: &[InkPx], mixed: bool) -> Self {
        let pairs = theirs.par_iter().zip(mine);
        let map: Vec<f32> = pairs
            .map(|(t, m)| {
                let clear = f64::from((t[3] - m[3]).abs()) * 100.0;
                let clear = if mixed { clear } else { 0.0 };
                let t = laid(kind, *t, mixed);
                kind.apart(t, kind.over_white(*m)).max(clear) as f32
            })
            .collect();
        let count = map.len().max(1) as f64;
        Self {
            average: map.iter().map(|&d| f64::from(d)).sum::<f64>() / count,
            largest: f64::from(map.iter().copied().fold(0.0, f32::max)),
            off: map.iter().filter(|&&d| d >= 2.0).count() as f64 * 100.0 / count,
            map,
        }
    }

    pub fn grade(&self) -> Grade {
        if self.average < 1.0 && self.off <= 1.0 {
            Grade::Matched
        } else if self.average < 3.0 {
            Grade::Close
        } else {
            Grade::Different
        }
    }
}

/// A pixel of Photoshop's picture over white, where `mixed` it is already. A
/// clear pixel is white whatever its numbers: they are not kept.
pub fn laid(kind: Kind, p: InkPx, mixed: bool) -> InkPx {
    if mixed && p[3] > 0.0 {
        [p[0], p[1], p[2], 1.0, p[4]]
    } else {
        kind.over_white(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: InkPx = [1.0, 0.0, 0.0, 1.0, 1.0];
    const BLUE: InkPx = [0.0, 0.0, 1.0, 1.0, 1.0];

    fn graded(wrong: usize) -> Grade {
        let mut mine = vec![RED; 1000];
        mine[..wrong].fill(BLUE);
        Measure::new(Kind::Rgb, &vec![RED; 1000], &mine, false).grade()
    }

    #[test]
    fn a_few_wrong_pixels_are_allowed_and_more_are_not() {
        assert_eq!(graded(0), Grade::Matched);
        assert_eq!(graded(10), Grade::Matched);
        assert_eq!(graded(11), Grade::Close);
        assert_eq!(graded(100), Grade::Different);
    }

    #[test]
    fn a_clear_pixel_is_not_a_white_one() {
        let clear = [0.0, 0.0, 0.0, 0.0, 1.0];
        let theirs = clear;
        let same = Measure::new(Kind::Rgb, &[theirs], &[clear], true);
        assert_eq!(same.largest, 0.0);
        let white = Measure::new(Kind::Rgb, &[theirs], &[[1.0; 5]], true);
        assert_eq!(white.largest, 100.0);
    }

    #[test]
    fn grades_are_found_by_their_names() {
        for g in Grade::ALL {
            assert_eq!(Grade::by_name(g.name()), Some(g));
        }
        assert!(Grade::Matched < Grade::Different);
    }
}
