//! Quick Selection over several colors, and the Magnetic Lasso where there is
//! nothing to follow.

#![allow(clippy::unwrap_used)]

use photogon_core::segment::{Image, Lasso, LassoSettings, RegionSettings, grow_region};

#[test]
fn a_stroke_over_many_colors_keeps_all_that_it_touched() {
    // A striped thing, black and white, on ground of a gray between the two.
    let (w, h) = (160, 120);
    let on = |x: usize, y: usize| (30..130).contains(&x) && (30..90).contains(&y);
    let px = (0..w * h).map(|i| {
        let (x, y) = (i % w, i / w);
        let v = match (on(x, y), x / 9 % 2) {
            (false, _) => 0.45 + (x * 7 + y * 13) as f32 % 5.0 * 0.004,
            (true, 0) => 0.03,
            _ => 0.95,
        };
        [v; 3]
    });
    let image = Image::new(w, h, px.collect());
    let settings = RegionSettings {
        radius: 8.0,
        ..RegionSettings::default()
    };
    let mask = grow_region(&image, &[(45.0, 60.0), (115.0, 60.0)], settings);
    for x in 45..115 {
        assert!(
            mask[60 * w + x] > 200,
            "left out at {x}: {}",
            mask[60 * w + x]
        );
    }
    let wrong = (0..w * h).filter(|i| (mask[*i] > 127) != on(i % w, i / w));
    assert!(wrong.count() < 100 * 60 / 50);
}

#[test]
fn magnetic_lasso_goes_straight_where_there_is_no_edge() {
    let image = Image::new(120, 90, vec![[0.5; 3]; 120 * 90]);
    let lasso = Lasso::new(&image, LassoSettings::default());
    let path = lasso.trace((10, 10), (100, 50));
    assert_eq!((path[0], path[path.len() - 1]), ((10, 10), (100, 50)));
    for (x, y) in path {
        let on = 10.0 + (x - 10) as f32 * 40.0 / 90.0;
        assert!((y as f32 - on).abs() <= 1.0, "{x} {y}");
    }
}
