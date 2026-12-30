//! How a dragged handle moves the four corners in each mode.

use egui::{pos2, vec2};
use photogon::transforming::{Grip, Mode, dragged_quad};

fn rect() -> [egui::Pos2; 4] {
    [
        pos2(0.0, 0.0),
        pos2(80.0, 0.0),
        pos2(80.0, 60.0),
        pos2(0.0, 60.0),
    ]
}

#[test]
fn a_skewed_corner_keeps_the_sides_parallel() {
    let q = dragged_quad(Mode::Skew, rect(), Grip::Corner(2), vec2(20.0, 10.0));
    assert_eq!(q[0], pos2(0.0, 0.0), "the opposite corner stays");
    assert_eq!(
        q[2],
        pos2(100.0, 70.0),
        "the corner goes where it is dragged"
    );
    assert_eq!(q[2] - q[1], q[3] - q[0], "opposite sides stay parallel");
    assert_eq!(q[1] - q[0], q[2] - q[3]);
}

#[test]
fn a_skewed_edge_slides_along_itself_only() {
    let q = dragged_quad(Mode::Skew, rect(), Grip::Edge(0), vec2(30.0, 25.0));
    assert_eq!(q[0], pos2(30.0, 0.0));
    assert_eq!(q[1], pos2(110.0, 0.0));
    assert_eq!(q[2], rect()[2]);
}

#[test]
fn perspective_moves_the_neighbours_the_other_way() {
    let q = dragged_quad(Mode::Perspective, rect(), Grip::Corner(0), vec2(10.0, 6.0));
    assert_eq!(q[0], pos2(10.0, 6.0));
    assert_eq!(q[1], pos2(70.0, 0.0), "along the top edge, the other way");
    assert_eq!(q[3], pos2(0.0, 54.0), "along the left edge, the other way");
    assert_eq!(q[2], rect()[2]);
}

#[test]
fn distort_takes_one_corner_or_two_with_an_edge() {
    let one = dragged_quad(Mode::Distort, rect(), Grip::Corner(1), vec2(5.0, -5.0));
    assert_eq!(one[1], pos2(85.0, -5.0));
    assert_eq!(one[0], rect()[0]);
    let two = dragged_quad(Mode::Distort, rect(), Grip::Edge(2), vec2(0.0, 9.0));
    assert_eq!(two[2], pos2(80.0, 69.0));
    assert_eq!(two[3], pos2(0.0, 69.0));
    let all = dragged_quad(Mode::Distort, rect(), Grip::Whole, vec2(3.0, 4.0));
    assert_eq!(all[0], pos2(3.0, 4.0));
    assert_eq!(all[2], pos2(83.0, 64.0));
}
