use super::*;

fn map(on: impl Fn(usize, usize) -> bool) -> Map {
    let v = |i: usize| f32::from(u8::from(on(i % 50, i / 50)));
    Map {
        w: 50,
        h: 50,
        data: (0..2500).map(v).collect(),
    }
}

fn found(sure: f32, map: Map) -> Found {
    Found { map, sure }
}

#[test]
fn the_answer_that_fills_the_box_wins_over_one_a_little_surer() {
    let r = Rect([10, 10, 39, 39]);
    let ring = map(|x, y| (10..40).contains(&x) && (10..25).contains(&y));
    let all = map(|x, y| (10..40).contains(&x) && (10..40).contains(&y));
    assert!(worth(&found(0.87, all.clone()), r) > worth(&found(0.89, ring), r));
    let speck = map(|x, y| x == 20 && y == 20);
    assert!(worth(&found(0.6, all), r) > worth(&found(0.95, speck), r));
    assert_eq!(worth(&found(1.0, map(|_, _| false)), r), 0.0);
}

#[test]
fn what_runs_along_the_box_is_behind_and_the_rest_are_things() {
    let r = Rect([1, 1, 48, 48]);
    let cup = |x: usize, y: usize| (15..35).contains(&x) && (20..40).contains(&y);
    let corner = |x: usize, y: usize| x + y < 20;
    let table = map(|x, y| !cup(x, y) && !corner(x, y));
    assert!(is_behind(&table, r) && along(cells(&table), 50, r) > BEHIND.0);
    assert!(!is_behind(&map(cup), r));
    // Only two of the sides, but nothing of the middle.
    let wall = map(|x, y| !cup(x, y) && (y < 25 || x < 5));
    assert!(is_behind(&wall, r));
    let all = things(&table, r);
    assert_eq!(all.len(), 1, "the dark corner is no thing");
    assert_eq!(Rect::round(&all[0], 50), Rect([15, 20, 34, 39]));
    let mid = middle(&all[0], 50, 50);
    assert!((22..28).contains(&(mid % 50)) && (27..33).contains(&(mid / 50)));
}

#[test]
fn a_thing_that_reaches_the_side_counts_when_none_stands_free() {
    let r = Rect([0, 0, 49, 49]);
    let person = |x: usize, y: usize| (10..40).contains(&x) && y > 12;
    let all = things(&map(|x, y| !person(x, y)), r);
    assert_eq!(all.len(), 1);
    assert_eq!(Rect::round(&all[0], 50), Rect([10, 13, 39, 49]));
}

#[test]
fn boxes_are_laid_on_the_map_and_back() {
    let m = map(|_, _| true);
    let r = Rect::of([100.0, 50.0, 300.0, 250.0], (500.0, 250.0), &m);
    assert_eq!(r, Rect([10, 10, 29, 49]));
    let back = r.pixels(&m, (500.0, 250.0), 0.0);
    assert_eq!(back, [100.0, 50.0, 300.0, 250.0]);
    assert_eq!(r.like(r), 1.0);
    assert_eq!(r.like(Rect([30, 10, 40, 49])), 0.0);
}

#[test]
fn a_ring_encloses_what_it_goes_round() {
    let ring = map(|x, y| (10..30).contains(&x) && (10..30).contains(&y) && !(x == 20 && y == 20));
    assert_eq!(enclosed(&ring), [20 * 50 + 20]);
    assert!(enclosed(&map(|x, _| x < 10)).is_empty());
}
