//! Guides: straight lines across the picture that tools snap to. They are
//! saved with the project and never change a pixel.

use kurbo::{Affine, Point};
use serde::{Deserialize, Serialize};

use super::Marks;
use crate::geom::IRect;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Orientation {
    /// A line across the picture at one height (`at` is a y).
    Horizontal,
    /// A line down the picture at one position across (`at` is an x).
    Vertical,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Guide {
    pub orientation: Orientation,
    /// Document pixels from the left (vertical guide) or top (horizontal).
    pub at: f32,
}

impl Guide {
    pub fn vertical(at: f32) -> Self {
        Self {
            orientation: Orientation::Vertical,
            at,
        }
    }

    pub fn horizontal(at: f32) -> Self {
        Self {
            orientation: Orientation::Horizontal,
            at,
        }
    }

    /// True if the guide lies inside the canvas (its edges count).
    pub fn inside(&self, canvas: IRect) -> bool {
        let (lo, hi) = match self.orientation {
            Orientation::Vertical => (canvas.x as f32, canvas.right() as f32),
            Orientation::Horizontal => (canvas.y as f32, canvas.bottom() as f32),
        };
        self.at >= lo && self.at <= hi
    }
}

impl Marks {
    /// Adds a guide unless one is already there. Returns its index.
    pub fn add_guide(&mut self, guide: Guide) -> usize {
        let same = |g: &Guide| g.orientation == guide.orientation && (g.at - guide.at).abs() < 1e-3;
        if let Some(i) = self.guides.iter().position(same) {
            return i;
        }
        self.guides.push(guide);
        self.guides.len() - 1
    }

    /// The guide whose line is within `within` pixels of the point, nearest
    /// first. The newest wins a tie.
    pub fn guide_near(&self, x: f32, y: f32, within: f32) -> Option<usize> {
        let gap = |g: &Guide| match g.orientation {
            Orientation::Vertical => (g.at - x).abs(),
            Orientation::Horizontal => (g.at - y).abs(),
        };
        self.guides
            .iter()
            .enumerate()
            .filter(|(_, g)| gap(g) <= within)
            .min_by(|a, b| gap(a.1).total_cmp(&gap(b.1)).then(b.0.cmp(&a.0)))
            .map(|(i, _)| i)
    }

    /// Carries the guides with the picture under `map`. A guide that does
    /// not stay straight up or across (a turn by some other angle) is dropped.
    pub(super) fn map_guides(&mut self, map: Affine) {
        const FAR: f64 = 1000.0;
        self.guides.retain_mut(|g| {
            let (a, b) = match g.orientation {
                Orientation::Vertical => (
                    Point::new(f64::from(g.at), 0.0),
                    Point::new(f64::from(g.at), FAR),
                ),
                Orientation::Horizontal => (
                    Point::new(0.0, f64::from(g.at)),
                    Point::new(FAR, f64::from(g.at)),
                ),
            };
            let (a, b) = (map * a, map * b);
            if (a.x - b.x).abs() < 1e-3 {
                *g = Guide::vertical(a.x as f32);
                true
            } else if (a.y - b.y).abs() < 1e-3 {
                *g = Guide::horizontal(a.y as f32);
                true
            } else {
                false
            }
        });
    }

    /// Drops guides that fall outside the canvas.
    pub(super) fn clip_guides(&mut self, canvas: IRect) {
        self.guides.retain(|g| g.inside(canvas));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::FRAC_PI_2;

    #[test]
    fn a_guide_is_added_once_and_found_by_distance() {
        let mut marks = Marks::default();
        let a = marks.add_guide(Guide::vertical(40.0));
        assert_eq!(marks.add_guide(Guide::vertical(40.0)), a);
        marks.add_guide(Guide::horizontal(10.0));
        assert_eq!(marks.guides.len(), 2);
        assert_eq!(marks.guide_near(42.0, 500.0, 3.0), Some(0));
        assert_eq!(marks.guide_near(500.0, 12.0, 3.0), Some(1));
        assert_eq!(marks.guide_near(50.0, 500.0, 3.0), None);
    }

    #[test]
    fn guides_follow_the_picture_through_flips_turns_and_crops() {
        let mut marks = Marks::default();
        marks.add_guide(Guide::vertical(30.0));
        marks.add_guide(Guide::horizontal(10.0));
        marks.map_guides(Affine::translate((-5.0, -2.0)));
        assert_eq!(marks.guides[0], Guide::vertical(25.0));
        assert_eq!(marks.guides[1], Guide::horizontal(8.0));
        // A quarter turn swaps the directions.
        marks.map_guides(Affine::rotate(FRAC_PI_2));
        assert_eq!(marks.guides[0].orientation, Orientation::Horizontal);
        assert_eq!(marks.guides[1].orientation, Orientation::Vertical);
        // Any other angle cannot keep a guide straight, so it goes.
        marks.map_guides(Affine::rotate(0.3));
        assert!(marks.guides.is_empty());
    }

    #[test]
    fn guides_outside_the_canvas_are_dropped() {
        let mut marks = Marks::default();
        marks.add_guide(Guide::vertical(30.0));
        marks.add_guide(Guide::vertical(300.0));
        marks.add_guide(Guide::horizontal(-4.0));
        marks.clip_guides(IRect::new(0, 0, 100, 100));
        assert_eq!(marks.guides, vec![Guide::vertical(30.0)]);
    }
}
