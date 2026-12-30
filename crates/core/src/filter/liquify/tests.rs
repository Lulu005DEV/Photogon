use super::*;

const BRUSH: Brush = Brush {
    radius: 40.0,
    density: 0.5,
    pressure: 1.0,
    rate: 0.5,
    pin: false,
};

#[test]
fn a_new_mesh_changes_nothing_and_a_push_moves_the_picture_with_the_brush() {
    let mut m = Mesh::new(200, 200);
    assert!(m.is_identity());
    m.push((100.0, 100.0), (120.0, 100.0), BRUSH);
    assert!(!m.is_identity());
    // The point under the brush now looks to its left for its colour.
    assert!(m.at(100.0, 100.0)[0] < -5.0);
    assert!(m.at(10.0, 10.0)[0].abs() < 1e-3, "far away is untouched");
}

#[test]
fn bloat_and_pucker_cancel_and_reconstruct_undoes_a_push() {
    let mut m = Mesh::new(200, 200);
    m.stamp(Tool::Bloat, (100.0, 100.0), BRUSH);
    m.stamp(Tool::Pucker, (100.0, 100.0), BRUSH);
    assert!(m.at(110.0, 100.0)[0].abs() < 0.05);
    m.push((100.0, 100.0), (130.0, 100.0), BRUSH);
    for _ in 0..60 {
        m.stamp(Tool::Reconstruct, (100.0, 100.0), BRUSH);
    }
    assert!(m.at(100.0, 100.0)[0].abs() < 0.5);
    m.reset();
    assert!(m.is_identity());
}

#[test]
fn twirl_turns_points_around_the_brush_centre() {
    let mut m = Mesh::new(200, 200);
    m.stamp(Tool::TwirlClockwise, (100.0, 100.0), BRUSH);
    let d = m.at(120.0, 100.0);
    assert!(d[1].abs() > 0.1, "{d:?}");
    assert!(m.at(100.0, 100.0)[0].abs() < 0.1, "the center stays");
}

#[test]
fn frozen_parts_stay_and_let_go_again() {
    let mut m = Mesh::new(200, 200);
    m.stamp(Tool::Freeze, (100.0, 100.0), BRUSH);
    assert!(m.held(100.0, 100.0) > 0.9 && m.held(10.0, 10.0) == 0.0);
    m.push((100.0, 100.0), (120.0, 100.0), BRUSH);
    assert!(m.at(100.0, 100.0)[0].abs() < 0.5);
    m.freeze_all(|v| 1.0 - v);
    assert!(m.held(100.0, 100.0) < 0.1 && m.held(10.0, 10.0) == 1.0);
    m.freeze_all(|_| 0.0);
    m.push((100.0, 100.0), (120.0, 100.0), BRUSH);
    assert!(m.at(100.0, 100.0)[0] < -5.0);
}

#[test]
fn push_left_goes_across_the_stroke() {
    let mut m = Mesh::new(200, 200);
    // Upwards: the picture moves to the left, so it looks to its right.
    m.push_left((100.0, 120.0), (100.0, 80.0), BRUSH);
    assert!(m.at(100.0, 100.0)[0] > 2.0, "{:?}", m.at(100.0, 100.0));
}
