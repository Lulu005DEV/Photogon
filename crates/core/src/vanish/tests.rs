use super::*;
use crate::IRect;
use crate::depth::Depth;
use crate::tile::Pixels;

/// Two walls of a box seen from the front, by a camera whose focal length is
/// 800: the near corner of the box is at x 0, and the walls go back at 45
/// degrees on each side.
fn seen(x: f64, y: f64, z: f64) -> (f64, f64) {
    // The camera looks down a little: with upright edges upright, one plane
    // does not say what the focal length is.
    let (sin, cos) = 0.25f64.sin_cos();
    let (y, z) = (y * cos - (z - 5.0) * sin, 5.0 + y * sin + (z - 5.0) * cos);
    (400.0 + 800.0 * x / z, 300.0 + 800.0 * y / z)
}

fn wall(way: f64) -> Corners {
    let far = 2.0 * std::f64::consts::FRAC_1_SQRT_2;
    let near = |y| seen(0.0, y, 5.0);
    let away = |y| seen(far * way, y, 5.0 + far);
    if way < 0.0 {
        [away(-1.0), near(-1.0), near(1.0), away(1.0)]
    } else {
        [near(-1.0), away(-1.0), away(1.0), near(1.0)]
    }
}

const SIZE: (u32, u32) = (800, 600);

#[test]
fn the_next_side_of_a_box_folds_onto_its_wall() {
    let mut planes = Planes::new(wall(-1.0));
    planes.wings.push(Wing {
        on: 0,
        side: Side::Right,
        angle: 90.0,
        length: 1.0,
    });
    let sheet = Sheet::new(&planes, SIZE).unwrap();
    assert!(sheet.sound);
    let got = sheet.panels[1].corners().unwrap();
    // The wall is square, so the wing is as long as the first plane is wide.
    for (a, b) in got.iter().zip(wall(1.0)) {
        assert!(
            (a.0 - b.0).hypot(a.1 - b.1) < 0.5,
            "{got:?} {:?}",
            wall(1.0)
        );
    }
    let (reach, off) = sheet.reach(0, Side::Right, 90.0, seen(1.0, 0.0, 6.0));
    let want = std::f64::consts::SQRT_2 / 2.0;
    assert!((reach - want).abs() < 0.02 && off < 3.0, "{reach} {off}");
}

#[test]
fn the_sheet_and_the_picture_agree_both_ways() {
    let mut planes = Planes::new(wall(-1.0));
    for (side, angle) in [(Side::Top, -90.0), (Side::Left, 0.0), (Side::Bottom, 40.0)] {
        planes.wings.push(Wing {
            on: 0,
            side,
            angle,
            length: 0.3,
        });
    }
    let sheet = Sheet::new(&planes, SIZE).unwrap();
    for p in &sheet.panels {
        let [l, t, r, b] = p.area;
        let (u, v) = (l + (r - l) * 0.3, t + (b - t) * 0.6);
        let (x, y) = p.out(u, v).unwrap();
        let (a, c) = p.back(x, y).unwrap();
        assert!((a - u).abs() < 1e-6 && (c - v).abs() < 1e-6);
    }
    // Along a shared edge both planes say the same.
    let [_, t, _, b] = sheet.panels[0].area;
    let (v, u) = ((t + b) / 2.0, 0.0);
    let (p, q) = (sheet.panels[0].out(u, v), sheet.panels[2].out(u, v));
    let ((x, y), (a, c)) = (p.unwrap(), q.unwrap());
    assert!((x - a).abs() < 1e-6 && (y - c).abs() < 1e-6);
}

#[test]
fn removing_a_plane_takes_what_hangs_on_it() {
    let wing = |on| Wing {
        on,
        side: Side::Right,
        angle: 90.0,
        length: 1.0,
    };
    let mut p = Planes::new(wall(-1.0));
    p.wings = vec![wing(0), wing(1), wing(0), wing(3)];
    assert!(p.remove(1));
    assert_eq!(p.wings.iter().map(|w| w.on).collect::<Vec<_>>(), [0, 1]);
    assert!(!p.remove(0));
}

fn checked() -> (Pixels, Sheet, IRect) {
    let planes = Planes::new(wall(-1.0));
    let sheet = Sheet::new(&planes, SIZE).unwrap();
    let canvas = IRect::new(0, 0, 800, 600);
    // A gray wall with a dark square on it at a fifth of its width.
    let long = sheet.long();
    let px: Vec<_> = (0..canvas.area() as i32)
        .map(|i| {
            let (x, y) = (f64::from(i % 800) + 0.5, f64::from(i / 800) + 0.5);
            let dark = sheet.find(x, y).is_some_and(|(_, u, v)| {
                (u / long - 0.2).abs() < 0.08 && (v / long - 0.5).abs() < 0.08
            });
            let g = if dark { 0.1 } else { 0.7 };
            [g, g, g, 1.0]
        })
        .collect();
    (
        Pixels::from_rect(Depth::Sixteen, canvas, &px),
        sheet,
        canvas,
    )
}

fn gray(p: &Pixels, sheet: &Sheet, u: f64, v: f64) -> f32 {
    let long = sheet.long();
    let (x, y) = sheet.out(u * long, v * long).unwrap();
    p.get(x as i32, y as i32)[0]
}

#[test]
fn the_stamp_copies_along_the_plane() {
    let (mut layer, sheet, canvas) = checked();
    let long = sheet.long();
    let from = layer.clone();
    let tip = Tip {
        radius: 0.12 * long,
        hardness: 0.9,
        opacity: 1.0,
    };
    let how = How::Copy(-0.5 * long, 0.0);
    let mut work = Work::new(&layer, &from, canvas, how, tip);
    let to = (0.7 * long, 0.5 * long);
    work.stroke(&mut layer, &sheet, to, to);
    work.end(&mut layer, &sheet);
    assert!(
        gray(&layer, &sheet, 0.7, 0.5) < 0.15,
        "the square is copied"
    );
    assert!(
        gray(&layer, &sheet, 0.76, 0.56) < 0.2,
        "as large as it is there"
    );
    assert!(gray(&layer, &sheet, 0.8, 0.5) > 0.6);
    assert!(
        gray(&layer, &sheet, 0.2, 0.5) < 0.15,
        "and is still where it was"
    );
}

#[test]
fn a_piece_is_lifted_and_laid_down_elsewhere() {
    let (mut layer, sheet, canvas) = checked();
    let long = sheet.long();
    let area = [0.1, 0.4, 0.3, 0.6].map(|v| v * long);
    let picture = lift(&layer, &sheet, area).unwrap();
    let mut float = Float::new(picture.into(), (0.7 * long, 0.2 * long), 0.4 * long);
    float.lay(&mut layer, &sheet, canvas);
    assert!(gray(&layer, &sheet, 0.7, 0.2) < 0.15);
    assert!(gray(&layer, &sheet, 0.82, 0.2) < 0.2, "twice as large");
    assert!(gray(&layer, &sheet, 0.88, 0.2) > 0.6);
    // Healing takes on the light round it.
    let lit: Vec<_> = layer
        .read_rect(canvas)
        .iter()
        .map(|p| [p[0] * 0.5, p[1] * 0.5, p[2] * 0.5, 1.0])
        .collect();
    let mut dim = Pixels::from_rect(Depth::Sixteen, canvas, &lit);
    float.center.1 = 0.75 * long;
    float.heal = Heal::On;
    float.lay(&mut dim, &sheet, canvas);
    let edge = gray(&dim, &sheet, 0.51, 0.75);
    assert!((edge - 0.35).abs() < 0.03, "no seam: {edge}");
}
