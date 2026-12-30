use super::*;

#[test]
fn mixes_between_stops() {
    let r = ColorRamp::two([0, 0, 0, 255], [200, 100, 0, 255]);
    let mid = r.at(0.5);
    assert!((mid[0] - 100.0 / 255.0).abs() < 1e-4 && mid[3] == 1.0);
    assert_eq!(r.at(-1.0), r.at(0.0));
    assert_eq!(r.at(2.0), r.at(1.0));
}

#[test]
fn fading_to_transparent_keeps_the_hue() {
    let r = ColorRamp::two([255, 0, 0, 255], [0, 0, 255, 0]);
    let half = r.at(0.5);
    assert!((half[3] - 0.5).abs() < 1e-4);
    assert!(half[0] > 0.99 && half[2] < 0.01, "{half:?}");
}

#[test]
fn opacity_stops_of_its_own_leave_the_colors_alone() {
    let mut r = ColorRamp::two([255, 0, 0, 255], [0, 0, 255, 255]);
    r.clear = vec![
        Clear {
            pos: 0.0,
            opacity: 0.0,
            mid: 0.5,
        },
        Clear {
            pos: 0.5,
            opacity: 1.0,
            mid: 0.5,
        },
    ];
    let quarter = r.at(0.25);
    assert!((quarter[0] - 0.75).abs() < 1e-4 && (quarter[3] - 0.5).abs() < 1e-4);
    assert_eq!(r.at(0.8)[3], 1.0);
    r.reverse();
    assert_eq!((r.clear[0].pos, r.at(1.0)[3]), (0.5, 0.0));
}

#[test]
fn a_middle_moves_where_two_colors_meet() {
    let mut r = ColorRamp::two([0, 0, 0, 255], [255, 255, 255, 255]);
    r.stops[0].mid = 0.25;
    assert!((r.at(0.25)[0] - 0.5).abs() < 1e-4);
    r.reverse();
    assert!((r.at(0.75)[0] - 0.5).abs() < 1e-4);
}

#[test]
fn two_stops_in_one_place_make_a_hard_edge() {
    let r = ColorRamp::of(vec![
        Stop::new(0.0, [0, 0, 0, 255]),
        Stop::new(0.5, [0, 0, 0, 255]),
        Stop::new(0.5, [255, 255, 255, 255]),
        Stop::new(1.0, [255, 255, 255, 255]),
    ]);
    assert_eq!((r.at(0.49)[0], r.at(0.51)[0]), (0.0, 1.0));
}

#[test]
fn tidy_sorts_and_refills_a_short_ramp() {
    let mut r = ColorRamp::of(vec![
        Stop::new(0.9, [1, 1, 1, 255]),
        Stop::new(-3.0, [2, 2, 2, 255]),
    ]);
    r.tidy();
    assert_eq!((r.stops[0].pos, r.stops[1].pos), (0.0, 0.9));
    r.stops.truncate(1);
    r.tidy();
    assert_eq!(r, ColorRamp::grey());
}

#[test]
fn stops_can_be_added_moved_removed_and_reversed() {
    let mut r = ColorRamp::two([255, 0, 0, 255], [0, 0, 255, 255]);
    let i = r.insert(0.5);
    assert_eq!(i, 1);
    assert_eq!(r.stops[1].color, [128, 0, 128, 255]);
    r.move_stop(1, 2.0);
    assert_eq!(r.stops[1].pos, 1.0, "cannot pass the next stop");
    r.move_stop(1, 0.25);
    assert_eq!(r.stops[1].pos, 0.25);
    r.reverse();
    assert_eq!(r.stops[0].color, [0, 0, 255, 255]);
    assert!((r.stops[1].pos - 0.75).abs() < 1e-6);
    assert!(r.remove(1));
    assert!(!r.remove(0), "two stops must stay");
}

#[test]
fn opacity_stops_are_changed_apart_from_the_colors() {
    let mut r = ColorRamp::two([255, 0, 0, 255], [0, 0, 255, 0]);
    assert!((r.at(0.5)[3] - 0.5).abs() < 0.01);
    let at = r.insert_clear(0.5);
    assert_eq!(at, 1);
    r.edit_clear(at, |c| c.opacity = 1.0);
    assert!((r.at(0.5)[3] - 1.0).abs() < 0.01);
    assert_eq!(r.stops.len(), 2, "the colors keep their stops");
    r.move_clear(at, 2.0);
    assert_eq!(r.clear[1].pos, 1.0, "not past the end");
    assert!(r.remove_clear(at) && !r.remove_clear(0));
}
