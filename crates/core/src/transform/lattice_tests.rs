use super::*;

fn near(a: [f64; 2], b: [f64; 2]) -> bool {
    (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-6
}

fn bent() -> Lattice {
    let mut l = Lattice::even(IRect::new(0, 0, 90, 60));
    l.points[5] = [50.0, 45.0];
    l.points[3] = [100.0, -20.0];
    l
}

#[test]
fn cuts_keep_the_shape() {
    let before = bent();
    let after = before.regrid(3, 2);
    assert_eq!((after.wide(), after.high()), (10, 7));
    for i in 0..=20 {
        let (u, v) = (f64::from(i) / 20.0, f64::from(20 - i) / 20.0);
        assert!(near(before.at(u, v), after.at(u, v)), "{u} {v}");
    }
}

#[test]
fn a_pull_brings_the_surface_along() {
    let mut l = bent().regrid(2, 2);
    let spot = l.place_of(l.at(0.3, 0.6)).unwrap_or_default();
    let before = l.at(spot.0, spot.1);
    l.pull(spot, [7.0, -4.0]);
    let after = l.at(spot.0, spot.1);
    assert!(near(after, [before[0] + 7.0, before[1] - 4.0]));
    assert!(l.place_of([-500.0, 0.0]).is_none());
}

#[test]
fn a_fitted_surface_goes_through_what_it_was_made_from() {
    let f = |u: f64, v: f64| [u * 90.0, v * 60.0 + (u * 6.0).sin() * 10.0];
    let l = Lattice::fit(f, 3, 1);
    for i in 0..=9 {
        let u = f64::from(i) / 9.0;
        assert!(near(l.at(u, 1.0), f(u, 1.0)), "{u}");
    }
}

#[test]
fn a_corner_takes_its_handles_along() {
    let mut l = Lattice::even(IRect::new(0, 0, 60, 60)).regrid(2, 1);
    l.drag(3, [0.0, 9.0]);
    assert_eq!(l.points[3], [30.0, 9.0]);
    assert_eq!(l.points[2], [20.0, 9.0]);
    assert_eq!(l.points[4], [40.0, 9.0]);
    l.drag(4, [0.0, 10.0]);
    assert!(l.points[2][1] < 9.0, "the handle across turns with it");
}
