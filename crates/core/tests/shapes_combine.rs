//! Combined shapes, custom shapes and old shape records.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use photogon_core::doc::{
    CombineOp, LineCap, LineJoin, ShapeKind, ShapePart, ShapeSpec, StrokeAlign, StrokeStyle,
};
use photogon_core::tile::Plane;
use photogon_core::vector::combine::{as_part, join};
use photogon_core::vector::custom::{CustomShape, starters};
use photogon_core::vector::render_shape;

type Ink = Plane<[u8; 4]>;

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

fn shape(kind: ShapeKind, w: f32, h: f32) -> ShapeSpec {
    ShapeSpec {
        kind,
        width: w,
        height: h,
        fill: Some(RED),
        ..ShapeSpec::default()
    }
}

fn alpha(p: &Ink, x: i32, y: i32) -> u8 {
    p.get(x, y)[3]
}

fn area(p: &Ink) -> usize {
    let b = p.alpha_bounds();
    let mut n = 0;
    for y in b.y..b.bottom() {
        for x in b.x..b.right() {
            n += usize::from(alpha(p, x, y) > 127);
        }
    }
    n
}

fn rect(x: f64, y: f64, size: f32) -> ShapeSpec {
    ShapeSpec {
        transform: [1.0, 0.0, 0.0, 1.0, x, y],
        ..shape(ShapeKind::Rectangle { radius: 0.0 }, size, size)
    }
}

#[test]
fn shapes_can_be_added_subtracted_and_intersected() {
    let a = rect(10.0, 10.0, 60.0);
    let b = rect(40.0, 40.0, 60.0);
    let with = |op| {
        let part = as_part(&b, (0, 0), op);
        render_shape(&join(&a, (0, 0), part))
    };
    let (add, sub) = (with(CombineOp::Add), with(CombineOp::Subtract));
    let (cut, xor) = (with(CombineOp::Intersect), with(CombineOp::Exclude));
    // Probe the first square only, the overlap and the second square only.
    let probes = [(20, 20), (55, 55), (90, 90)];
    let seen = |p: &Ink| probes.map(|(x, y)| alpha(p, x, y) > 127);
    assert_eq!(seen(&add), [true, true, true]);
    assert_eq!(seen(&sub), [true, false, false]);
    assert_eq!(seen(&cut), [false, true, false]);
    assert_eq!(seen(&xor), [true, false, true]);
    // Subtracting keeps a clean edge where the second shape cuts in.
    assert_eq!(alpha(&sub, 55, 39), 255);
    assert_eq!(alpha(&sub, 55, 41), 0);
}

#[test]
fn combined_shapes_take_the_style_of_the_first_and_can_grow() {
    let mut a = rect(0.0, 0.0, 40.0);
    a.stroke = Some(StrokeStyle::solid(BLUE, 4.0));
    let two = join(
        &a,
        (0, 0),
        as_part(&rect(60.0, 0.0, 40.0), (0, 0), CombineOp::Add),
    );
    assert_eq!(two.fill, a.fill);
    assert_eq!(two.stroke, a.stroke);
    let ShapeKind::Combined { parts } = &two.kind else {
        panic!("not combined");
    };
    assert_eq!(parts.len(), 2);
    // A third part is added to the same list, not nested.
    let three: ShapeSpec = join(
        &two,
        (0, 0),
        as_part(&rect(30.0, 60.0, 40.0), (0, 0), CombineOp::Add),
    );
    let ShapeKind::Combined { parts } = &three.kind else {
        panic!("not combined");
    };
    assert_eq!(parts.len(), 3);
    assert!(
        parts
            .iter()
            .all(|p: &ShapePart| !matches!(p.kind, ShapeKind::Combined { .. }))
    );
    // The outline is stroked as one, so the two squares' strokes meet the
    // fill only on the outside edge of the whole.
    let p = render_shape(&three);
    assert_eq!(alpha(&p, 20, 20), 255);
    assert!(area(&p) > 3 * 40 * 40);
}

#[test]
fn custom_shapes_stretch_to_any_box() {
    let all = starters();
    assert_eq!(all.len(), 6);
    for s in &all {
        assert!(!s.commands.is_empty(), "{} has an outline", s.name);
        let spec = shape(
            ShapeKind::Custom {
                commands: s.commands.clone(),
            },
            80.0,
            50.0,
        );
        let b = render_shape(&spec).alpha_bounds();
        assert!(
            (78..=82).contains(&b.w) && (48..=52).contains(&b.h),
            "{} fills its box: {b:?}",
            s.name
        );
    }
    let cmds = &all[0].commands;
    let wide = render_shape(&shape(
        ShapeKind::Custom {
            commands: cmds.clone(),
        },
        200.0,
        20.0,
    ));
    assert!(wide.alpha_bounds().w >= 198);
    let drawn = CustomShape::new(
        "Mine",
        &[
            photogon_core::doc::PathCmd::Move([100.0, 100.0]),
            photogon_core::doc::PathCmd::Line([300.0, 100.0]),
            photogon_core::doc::PathCmd::Line([200.0, 150.0]),
            photogon_core::doc::PathCmd::Close,
        ],
    )
    .unwrap();
    assert!((drawn.aspect - 4.0).abs() < 1e-4);
    assert!(CustomShape::new("Empty", &[]).is_none());
}

#[test]
fn custom_shapes_are_kept_in_a_file() {
    let dir = std::env::temp_dir().join(format!("photogon-shapes-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("shapes.json");
    let list = starters();
    photogon_core::vector::custom::save(&file, &list).unwrap();
    let (back, notes) = photogon_core::vector::custom::load(&file);
    assert!(notes.is_empty());
    assert_eq!(back, list);
    std::fs::write(&file, "not json").unwrap();
    let (none, notes) = photogon_core::vector::custom::load(&file);
    assert!(
        none.is_empty() && notes.len() == 1,
        "a bad file is reported"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn old_stroke_and_shape_records_still_load() {
    // As 0.1.0 wrote them: no cap, join, alignment, dash or paint.
    let old = r#"{"kind":{"Rectangle":{"radius":4.0}},"width":10.0,"height":10.0,
        "fill":[1,2,3,255],"stroke":{"color":[0,0,0,255],"width":2.0},
        "transform":[1.0,0.0,0.0,1.0,0.0,0.0]}"#;
    let spec: ShapeSpec = serde_json::from_str(old).unwrap();
    let line = spec.stroke.unwrap();
    assert_eq!(
        (line.cap, line.join, line.align),
        (LineCap::Round, LineJoin::Round, StrokeAlign::Centre)
    );
    assert!(!line.is_dashed() && spec.paint.is_none());
    let again: ShapeSpec = serde_json::from_str(&serde_json::to_string(&spec).unwrap()).unwrap();
    assert_eq!(again, spec);
}
