//! Tests of the tips that change (`special.rs`).

use super::dab::Dab;
use super::mask_image::Mask;
use super::special::Tuft;
use super::tips::{Bundle, Point};
use super::{BrushSettings, TipKind};
use crate::paint::pen::Pen;

fn dab(size: f32) -> Dab {
    Dab {
        size,
        ..Dab::default()
    }
}

fn sum(m: &Mask) -> f32 {
    m.data.iter().map(|v| f32::from(*v)).sum::<f32>() / 255.0 / (m.w * m.h) as f32
}

#[test]
fn more_and_thicker_bristles_cover_more_and_points_touch_when_pressed() {
    let mut b = BrushSettings {
        tip: TipKind::Bristle,
        ..BrushSettings::default()
    };
    let cover = |b: &BrushSettings, pressure: f32| {
        let mut t = Tuft::new(b, 0.0).unwrap();
        let mut d = dab(80.0);
        d.pen = Pen::pressed(pressure);
        sum(&t.picture(b, &d).unwrap())
    };
    let few = cover(&b, 1.0);
    b.bristle.bristles = 1.0;
    let many = cover(&b, 1.0);
    b.bristle.thickness = 1.0;
    assert!(few < many && many < cover(&b, 1.0));
    b.bristle.shape = Bundle::RoundPoint;
    assert!(cover(&b, 0.2) < cover(&b, 1.0) * 0.5);
}

#[test]
fn a_point_wears_off_and_gets_wider() {
    let mut b = BrushSettings {
        tip: TipKind::Erodible,
        ..BrushSettings::default()
    };
    b.erodible.softness = 1.0;
    let mut t = Tuft::new(&b, 0.0).unwrap();
    let first = sum(&t.picture(&b, &dab(40.0)).unwrap());
    for _ in 0..300 {
        t.picture(&b, &dab(40.0));
    }
    let later = sum(&t.picture(&b, &dab(40.0)).unwrap());
    assert!(later > first * 4.0, "{first} {later}");
    assert!(t.wear > 0.5);
    b.erodible.softness = 0.0;
    let mut hard = Tuft::new(&b, 0.0).unwrap();
    (0..300).for_each(|_| {
        hard.picture(&b, &dab(40.0));
    });
    assert_eq!(hard.wear, 0.0);
}

#[test]
fn a_square_stick_touches_with_all_of_its_end() {
    let mut b = BrushSettings {
        tip: TipKind::Erodible,
        ..BrushSettings::default()
    };
    b.erodible.shape = Point::Square;
    b.erodible.softness = 0.0;
    let mut t = Tuft::new(&b, 0.0).unwrap();
    let m = t.picture(&b, &dab(40.0)).unwrap();
    assert!(sum(&m) > 0.85, "{}", sum(&m));
}

#[test]
fn spray_has_drops_that_differ_from_dab_to_dab() {
    let b = BrushSettings {
        tip: TipKind::Airbrush,
        hardness: 0.0,
        ..BrushSettings::default()
    };
    let mut t = Tuft::new(&b, 0.0).unwrap();
    let (one, two) = (
        t.picture(&b, &dab(60.0)).unwrap(),
        t.picture(&b, &dab(60.0)).unwrap(),
    );
    assert_ne!(one, two);
    assert!(sum(&one) > 0.05);
}
