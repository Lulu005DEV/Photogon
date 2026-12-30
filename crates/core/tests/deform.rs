//! Distort, Perspective, Warp and Puppet Warp: meshes and what they do to
//! layers.

#![allow(clippy::unwrap_used)]

use photogon_core::text::FontLibrary;
use photogon_core::transform::{
    self, Deform, Pin, Quality, grid_mesh, identity_grid, perspective_mesh, puppet_mesh,
    puppet_point, quad_mesh,
};
use photogon_core::{Document, IRect};

const RED: [u8; 4] = [200, 10, 10, 255];

fn fonts() -> FontLibrary {
    FontLibrary::new(Vec::new())
}

/// A transparent document with a red `w` × `h` block at (`x`, `y`).
fn block(x: i32, y: i32, w: i32, h: i32) -> Document {
    let mut d = Document::new(200, 150, None);
    let n = (w * h) as usize;
    d.active_layer_mut()
        .unwrap()
        .write_canvas8(IRect::new(x, y, w, h), &vec![RED; n]);
    d
}

fn alpha(d: &Document, x: i32, y: i32) -> u8 {
    d.active_layer().unwrap().pixels.get8(x, y)[3]
}

fn apply(d: &mut Document, map: impl Into<Deform>, quality: Quality) {
    let id = d.active.unwrap();
    assert!(transform::free_transform(d, id, map, quality, &mut fonts()));
}

#[test]
fn a_mesh_that_moves_nothing_changes_nothing() {
    let mut d = block(20, 20, 60, 40);
    let rect = IRect::new(20, 20, 60, 40);
    let r = rect;
    let same = [
        (20.0, 20.0),
        (f64::from(r.right()), 20.0),
        (f64::from(r.right()), f64::from(r.bottom())),
        (20.0, f64::from(r.bottom())),
    ];
    apply(&mut d, quad_mesh(rect, &same, 8).unwrap(), Quality::Nearest);
    assert_eq!(d.active_layer().unwrap().pixel_bounds(), rect);
    assert_eq!(alpha(&d, 20, 20), 255);
    assert_eq!(alpha(&d, 79, 59), 255);
}

#[test]
fn moving_the_top_corners_makes_a_trapezoid() {
    let mut d = block(20, 20, 100, 50);
    let rect = IRect::new(20, 20, 100, 50);
    // The top edge shrinks to the middle 60 pixels.
    let to = [(40.0, 20.0), (100.0, 20.0), (120.0, 70.0), (20.0, 70.0)];
    apply(&mut d, quad_mesh(rect, &to, 24).unwrap(), Quality::Final);
    assert_eq!(alpha(&d, 25, 22), 0, "the top left corner is cut away");
    assert_eq!(alpha(&d, 70, 22), 255, "the middle of the top edge is full");
    assert_eq!(alpha(&d, 25, 68), 255, "the bottom edge keeps its width");
    let width = |y: i32| (0..200).filter(|&x| alpha(&d, x, y) > 127).count();
    assert!(width(25) < width(65), "wider towards the bottom");
    assert!((width(22) as i32 - 63).abs() <= 3, "{}", width(22));
}

#[test]
fn crossed_corners_are_refused() {
    let rect = IRect::new(0, 0, 100, 50);
    let bowtie = [(0.0, 0.0), (100.0, 50.0), (100.0, 0.0), (0.0, 50.0)];
    assert!(quad_mesh(rect, &bowtie, 8).is_none());
    assert!(perspective_mesh(rect, &bowtie, &bowtie, 8).is_none());
}

#[test]
fn a_warp_grid_that_has_not_moved_is_the_identity() {
    let rect = IRect::new(10, 10, 90, 60);
    let mut d = block(10, 10, 90, 60);
    let grid = identity_grid(rect);
    apply(
        &mut d,
        grid_mesh(rect, &grid, 16).unwrap(),
        Quality::Nearest,
    );
    let b = d.active_layer().unwrap().pixel_bounds();
    assert!(
        (b.x - 10).abs() <= 1 && (b.w - 90).abs() <= 1 && (b.h - 60).abs() <= 1,
        "{b:?}"
    );
}

#[test]
fn dragging_a_warp_point_bends_the_edge() {
    let rect = IRect::new(20, 20, 90, 60);
    let mut d = block(20, 20, 90, 60);
    let mut grid = identity_grid(rect);
    // Pull the two middle points of the top row up by 20 pixels.
    grid[1][1] -= 20.0;
    grid[2][1] -= 20.0;
    apply(&mut d, grid_mesh(rect, &grid, 24).unwrap(), Quality::Final);
    assert_eq!(
        alpha(&d, 65, 12),
        255,
        "the top edge bulges upwards in the middle"
    );
    assert_eq!(alpha(&d, 23, 12), 0, "the corners stay where they were");
    assert_eq!(alpha(&d, 65, 78), 255);
}

#[test]
fn pins_move_points_rigidly() {
    // One pin dragged is a plain move.
    let one = [Pin {
        from: [10.0, 10.0],
        to: [30.0, 15.0],
    }];
    let p = puppet_point(&one, [50.0, 40.0]);
    assert!(
        (p[0] - 70.0).abs() < 1e-6 && (p[1] - 45.0).abs() < 1e-6,
        "{p:?}"
    );
    // Two pins turn everything a quarter turn about the first.
    let two = [
        Pin {
            from: [0.0, 0.0],
            to: [0.0, 0.0],
        },
        Pin {
            from: [100.0, 0.0],
            to: [0.0, 100.0],
        },
    ];
    let p = puppet_point(&two, [50.0, 0.0]);
    assert!(p[0].abs() < 1e-6 && (p[1] - 50.0).abs() < 1e-6, "{p:?}");
    // A pin that did not move holds its place.
    assert_eq!(puppet_point(&two, [100.0, 0.0]), [0.0, 100.0]);
}

#[test]
fn a_puppet_warp_leaves_the_far_end_alone() {
    let rect = IRect::new(20, 20, 120, 40);
    let mut d = block(20, 20, 120, 40);
    // Hold the left end, lift the right end by 30.
    let pins = [
        Pin {
            from: [22.0, 40.0],
            to: [22.0, 40.0],
        },
        Pin {
            from: [138.0, 40.0],
            to: [138.0, 10.0],
        },
    ];
    apply(
        &mut d,
        puppet_mesh(rect, &pins, 32).unwrap(),
        Quality::Final,
    );
    assert_eq!(alpha(&d, 30, 45), 255, "near the held pin");
    assert_eq!(alpha(&d, 130, 15), 255, "the lifted end is higher");
    assert_eq!(alpha(&d, 130, 55), 0, "and has left its old place");
}
