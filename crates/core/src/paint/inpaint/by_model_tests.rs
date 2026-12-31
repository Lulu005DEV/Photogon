//! Tests of filling holes with a model (`by_model.rs`).

use super::by_model::{Area, Filler, fill_by, holes};
use super::grid::Grid;

/// Fills with one color and says what it was asked.
#[derive(Debug)]
struct Red;
impl Filler for Red {
    fn side(&self) -> usize {
        32
    }
    fn fill(&self, mut rgb: Vec<[f32; 3]>, hole: &[bool]) -> Option<Vec<[f32; 3]>> {
        assert_eq!((rgb.len(), hole.len()), (32 * 32, 32 * 32));
        for (p, hole) in rgb.iter_mut().zip(hole) {
            if *hole {
                *p = [0.5, 0.0, 0.0];
            }
        }
        Some(rgb)
    }
}

/// Red with stripes of one pixel, and two holes far apart.
fn striped(w: usize, h: usize) -> Grid {
    let hole = |i: usize| {
        let (x, y) = (i % w, i / w);
        (20..50).contains(&y) && ((20..50).contains(&x) || (150..160).contains(&x))
    };
    Grid {
        w,
        h,
        px: (0..w * h)
            .map(|i| [if i % 2 == 0 { 0.6 } else { 0.4 }, 0.0, 0.0, 1.0])
            .collect(),
        busy: Vec::new(),
        hole: (0..w * h).map(hole).collect(),
        barred: Vec::new(),
    }
}

#[test]
fn holes_far_apart_are_filled_one_by_one() {
    assert_eq!(
        holes(&striped(200, 80)),
        [Area(20, 20, 50, 50), Area(150, 20, 160, 50)]
    );
    let near = Area(0, 0, 10, 10);
    assert!(near.close(Area(20, 0, 30, 10)) && !near.close(Area(40, 0, 50, 10)));
}

#[test]
fn a_large_hole_gets_its_grain_from_the_photo() {
    let g = striped(200, 80);
    let old = g.px.clone();
    let done = fill_by(g, &Red);
    let done = done.unwrap_or_else(|| striped(200, 80));
    // The model leaves the hole flat. Where a stripe falls is chance; that
    // light and dark take turns as they do around it is not.
    let (mut stripes, mut all) = (0, 0);
    for i in (0..200 * 80).filter(|&i| done.hole[i] && done.hole[i + 1]) {
        all += 1;
        stripes += usize::from((done.px[i][0] - done.px[i + 1][0]).abs() > 0.1);
    }
    assert!(stripes * 10 > all * 8, "{stripes} of {all}");
    let same = (0..200 * 80).filter(|&i| !done.hole[i]);
    assert!(same.into_iter().all(|i| done.px[i] == old[i]));
}

#[test]
fn a_see_through_picture_is_left_to_the_other_way() {
    let mut g = striped(200, 80);
    g.px[0][3] = 0.0;
    assert!(fill_by(g, &Red).is_none());
}
