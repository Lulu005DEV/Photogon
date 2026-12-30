//! Warped text, text on a path, vertical type, and what text turns into.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use photogon_core::doc::{PathCmd, TextPath, TextSpec, TextWarp, WarpStyle};
use photogon_core::tile::Plane;

fn line(text: &str) -> TextSpec {
    TextSpec {
        text: text.into(),
        family: "Outfit".into(),
        size: 60.0,
        transform: [1.0, 0.0, 0.0, 1.0, 300.0, 300.0],
        ..TextSpec::default()
    }
}

/// The topmost opaque row in columns `x0..x1`.
fn top(plane: &Plane<[u8; 4]>, x0: i32, x1: i32) -> i32 {
    let b = plane.alpha_bounds();
    (b.y..b.bottom())
        .find(|&y| (x0..x1).any(|x| plane.get(x, y)[3] > 128))
        .unwrap_or(i32::MAX)
}

fn ink(plane: &Plane<[u8; 4]>) -> u64 {
    let b = plane.alpha_bounds();
    (b.y..b.bottom())
        .flat_map(|y| (b.x..b.right()).map(move |x| (x, y)))
        .map(|(x, y)| u64::from(plane.get(x, y)[3]))
        .sum()
}

#[test]
fn every_warp_style_draws_and_zero_bend_changes_nothing() {
    let mut f = common::fonts();
    let plain = f.render(&line("Warp me"));
    for style in WarpStyle::ALL {
        let mut spec = line("Warp me");
        spec.warp = Some(TextWarp {
            bend: 0.0,
            ..TextWarp::new(style)
        });
        let flat = f.render(&spec);
        let (a, b) = (plain.alpha_bounds(), flat.alpha_bounds());
        assert!(
            (a.w - b.w).abs() <= 1 && (a.h - b.h).abs() <= 1,
            "{style:?}: {a:?} vs {b:?}"
        );
        for bend in [0.6, -0.6, 1.0] {
            spec.warp = Some(TextWarp {
                bend,
                ..TextWarp::new(style)
            });
            let bent = f.render(&spec);
            assert!(ink(&bent) > 1000, "{style:?} {bend} still has text");
            assert!(!bent.same_as(&plain), "{style:?} {bend} changed the shape");
        }
    }
}

#[test]
fn arc_raises_the_middle_and_bulge_and_squeeze_change_the_height() {
    let mut f = common::fonts();
    let plain = f.render(&line("Warp me"));
    let b = plain.alpha_bounds();
    let mut spec = line("Warp me");
    spec.warp = Some(TextWarp {
        bend: 0.6,
        ..TextWarp::new(WarpStyle::Arc)
    });
    let arc = f.render(&spec);
    let (mid, edge) = (
        top(&arc, b.x + b.w / 2 - 10, b.x + b.w / 2 + 10),
        top(&arc, b.x, b.x + 15),
    );
    assert!(
        mid < edge - 10,
        "middle {mid} is higher than the left end {edge}"
    );
    spec.warp = Some(TextWarp {
        bend: -0.6,
        ..TextWarp::new(WarpStyle::Arc)
    });
    let down = f.render(&spec);
    assert!(top(&down, b.x + b.w / 2 - 10, b.x + b.w / 2 + 10) > top(&down, b.x, b.x + 15) + 10);
    spec.warp = Some(TextWarp {
        bend: 0.6,
        ..TextWarp::new(WarpStyle::Bulge)
    });
    assert!(
        f.render(&spec).alpha_bounds().h > b.h + 10,
        "bulge makes it taller"
    );
    spec.warp = Some(TextWarp {
        bend: 0.6,
        ..TextWarp::new(WarpStyle::Squeeze)
    });
    // Its ends move in, as in the files made with Photoshop.
    assert!(
        f.render(&spec).alpha_bounds().w < b.w - 20,
        "squeeze makes it narrower"
    );
    spec.warp = Some(TextWarp {
        bend: 1.0,
        ..TextWarp::new(WarpStyle::Arch)
    });
    let arch = f.render(&spec).alpha_bounds();
    assert!(arch.h > b.h + 25, "arch: {arch:?} vs {b:?}");
}

#[test]
fn distortion_and_the_vertical_axis() {
    let mut f = common::fonts();
    let plain = f.render(&line("Distort"));
    let mut spec = line("Distort");
    spec.warp = Some(TextWarp {
        bend: 0.0,
        v_distort: 0.8,
        ..TextWarp::new(WarpStyle::Arc)
    });
    assert!(
        f.render(&spec).alpha_bounds().w > plain.alpha_bounds().w,
        "one edge is wider"
    );
    spec.warp = Some(TextWarp {
        bend: 0.0,
        h_distort: 0.8,
        ..TextWarp::new(WarpStyle::Arc)
    });
    // Horizontal Distortion has one side come nearer: the right one here.
    let turned = f.render(&spec);
    let b = turned.alpha_bounds();
    let left = top(&turned, b.x, b.x + 30);
    let right = top(&turned, b.right() - 30, b.right());
    assert!(right < left - 5, "one side is taller: {left} {right}");
    spec.warp = Some(TextWarp {
        bend: 0.6,
        vertical: true,
        ..TextWarp::new(WarpStyle::Arc)
    });
    let sideways = f.render(&spec).alpha_bounds();
    assert!(sideways.w != plain.alpha_bounds().w || sideways.h != plain.alpha_bounds().h);
}

fn on(commands: Vec<PathCmd>, start: f32, flip: bool) -> TextSpec {
    let mut spec = line("Along");
    spec.transform = photogon_core::doc::IDENTITY;
    spec.on_path = Some(TextPath {
        commands,
        start,
        flip,
        dynamic: None,
    });
    spec
}

fn straight(len: f32) -> Vec<PathCmd> {
    vec![
        PathCmd::Move([100.0, 200.0]),
        PathCmd::Line([100.0 + len, 200.0]),
    ]
}

#[test]
fn text_on_a_straight_path_sits_on_it() {
    let mut f = common::fonts();
    let mut spec = on(straight(600.0), 0.0, false);
    let b = f.render(&spec).alpha_bounds();
    assert!(b.x >= 98 && b.x < 125, "starts at the path start: {b:?}");
    assert!(
        b.bottom() > 195 && b.bottom() < 215 && b.y < 175,
        "letters stand on y=200: {b:?}"
    );
    spec.on_path.as_mut().unwrap().start = 200.0;
    let moved = f.render(&spec).alpha_bounds();
    assert!(
        (moved.x - b.x - 200).abs() <= 2,
        "start offset moves the text along the path"
    );
    spec.on_path.as_mut().unwrap().start = 900.0;
    assert_eq!(ink(&f.render(&spec)), 0, "past the end nothing is drawn");
}

#[test]
fn text_on_a_curve_turns_with_it() {
    let mut f = common::fonts();
    let k = 0.5523 * 150.0;
    let mut spec = on(
        vec![
            PathCmd::Move([300.0, 150.0]),
            PathCmd::Cubic([300.0 + k, 150.0], [450.0, 300.0 - k], [450.0, 300.0]),
            PathCmd::Cubic([450.0, 300.0 + k], [300.0 + k, 450.0], [300.0, 450.0]),
            PathCmd::Cubic([300.0 - k, 450.0], [150.0, 300.0 + k], [150.0, 300.0]),
            PathCmd::Cubic([150.0, 300.0 - k], [300.0 - k, 150.0], [300.0, 150.0]),
        ],
        0.0,
        false,
    );
    spec.text = "Around the circle".into();
    let b = f.render(&spec).alpha_bounds();
    assert!(b.h > 150, "text goes round the bend: {b:?}");
    let flipped = {
        spec.on_path.as_mut().unwrap().flip = true;
        f.render(&spec).alpha_bounds()
    };
    assert!(flipped != b, "flipping runs the other way");
}
