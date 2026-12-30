//! The inpainting engine behind the Spot Healing Brush, Remove and Content-
//! Aware Move.

#![allow(clippy::unwrap_used)]

use photogon_core::color::WHITE;
use photogon_core::paint::{Inpaint, inpaint};
use photogon_core::tile::Plane;
use photogon_core::{Document, LayerId};

/// A picture made by `colour(x, y)`.
fn picture(w: i32, h: i32, colour: impl Fn(i32, i32) -> [u8; 4]) -> (Document, LayerId) {
    let mut doc = Document::new(w as u32, h as u32, Some(WHITE));
    let id = doc.active.unwrap();
    let layer = doc.layer_mut(id).unwrap();
    for y in 0..h {
        for x in 0..w {
            layer.pixels.set8(x, y, colour(x, y));
        }
    }
    (doc, id)
}

fn hole(x0: i32, y0: i32, x1: i32, y1: i32) -> Plane<u8> {
    let mut plane = Plane::new(0u8);
    for y in y0..y1 {
        for x in x0..x1 {
            plane.set(x, y, 255);
        }
    }
    plane
}

fn stripes(x: i32, _y: i32) -> [u8; 4] {
    if (x / 4) % 2 == 0 {
        [220, 40, 40, 255]
    } else {
        [30, 30, 160, 255]
    }
}

fn grab(doc: &Document, id: LayerId) -> Vec<[u8; 4]> {
    let layer = doc.layer(id).unwrap();
    (0..doc.height as i32)
        .flat_map(|y| (0..doc.width as i32).map(move |x| (x, y)))
        .map(|(x, y)| layer.pixels.get8(x, y))
        .collect()
}

#[test]
fn stripes_carry_on_through_the_hole() {
    let (mut doc, id) = picture(96, 64, stripes);
    let before = grab(&doc, id);
    assert!(inpaint(
        &mut doc,
        id,
        &hole(38, 22, 58, 42),
        &Inpaint::SPOT,
        1.0
    ));
    let after = grab(&doc, id);
    let mut wrong = 0;
    for y in 22..42 {
        for x in 38..58 {
            let i = (y * 96 + x) as usize;
            let off = (0..3).any(|k| before[i][k].abs_diff(after[i][k]) > 40);
            wrong += usize::from(off);
        }
    }
    assert!(
        wrong < 20 * 20 / 10,
        "{wrong} of 400 pixels broke the pattern"
    );
}

#[test]
fn a_flat_colour_stays_flat() {
    let (mut doc, id) = picture(60, 60, |_, _| [90, 140, 60, 255]);
    inpaint(&mut doc, id, &hole(25, 25, 35, 35), &Inpaint::SPOT, 1.0);
    for p in grab(&doc, id) {
        assert!(p[0].abs_diff(90) <= 1 && p[1].abs_diff(140) <= 1 && p[2].abs_diff(60) <= 1);
    }
}

#[test]
fn pixels_well_away_from_the_hole_do_not_change() {
    let (mut doc, id) = picture(80, 60, |x, y| [(x * 3) as u8, (y * 4) as u8, 90, 255]);
    let before = grab(&doc, id);
    inpaint(&mut doc, id, &hole(30, 20, 44, 34), &Inpaint::SPOT, 1.0);
    let after = grab(&doc, id);
    for y in 0..60 {
        for x in 0..80 {
            if !(28..46).contains(&x) || !(18..36).contains(&y) {
                assert_eq!(before[y * 80 + x], after[y * 80 + x], "({x},{y})");
            }
        }
    }
}

#[test]
fn the_same_hole_gives_the_same_fill() {
    let make = || {
        let (mut doc, id) = picture(70, 50, |x, y| [((x * 7 + y * 3) % 200) as u8, 80, 120, 255]);
        inpaint(&mut doc, id, &hole(25, 15, 40, 30), &Inpaint::SPOT, 1.0);
        grab(&doc, id)
    };
    assert_eq!(make(), make());
}

#[test]
fn a_smooth_slope_is_continued_smoothly() {
    let (mut doc, id) = picture(90, 60, |x, y| [(x * 2) as u8, (y * 3) as u8, 100, 255]);
    let before = grab(&doc, id);
    inpaint(&mut doc, id, &hole(35, 20, 55, 40), &Inpaint::SPOT, 1.0);
    let after = grab(&doc, id);
    let mut total = 0u32;
    for y in 20..40 {
        for x in 35..55 {
            let i = y * 90 + x;
            total += (0..3)
                .map(|k| u32::from(before[i][k].abs_diff(after[i][k])))
                .sum::<u32>();
        }
    }
    assert!(total / (400 * 3) < 14, "mean error {}", total / (400 * 3));
}

#[test]
fn the_selection_limits_where_the_fill_lands() {
    let (mut doc, id) = picture(70, 50, stripes);
    doc.selection = Some(hole(0, 0, 33, 50));
    let before = grab(&doc, id);
    inpaint(&mut doc, id, &hole(25, 15, 45, 35), &Inpaint::SPOT, 1.0);
    let after = grab(&doc, id);
    for y in 15..35 {
        for x in 36..45 {
            let i = y * 70 + x;
            assert_eq!(before[i], after[i], "({x},{y}) is outside the selection");
        }
    }
}

#[test]
fn a_hole_with_nothing_to_copy_from_does_not_panic() {
    let (mut doc, id) = picture(12, 12, |x, _| [(x * 20) as u8, 50, 50, 255]);
    assert!(inpaint(
        &mut doc,
        id,
        &hole(0, 0, 12, 12),
        &Inpaint::SPOT,
        1.0
    ));
}

#[test]
fn a_locked_layer_is_left_alone() {
    let (mut doc, id) = picture(40, 40, stripes);
    doc.layer_mut(id).unwrap().props.locks.pixels = true;
    assert!(!inpaint(
        &mut doc,
        id,
        &hole(10, 10, 20, 20),
        &Inpaint::SPOT,
        1.0
    ));
}

#[test]
fn partial_opacity_keeps_part_of_the_old_pixels() {
    let (mut doc, id) = picture(60, 60, |x, y| {
        if (25..35).contains(&x) && (25..35).contains(&y) {
            [250, 250, 250, 255]
        } else {
            [90, 140, 60, 255]
        }
    });
    inpaint(&mut doc, id, &hole(25, 25, 35, 35), &Inpaint::SPOT, 0.5);
    let p = doc.layer(id).unwrap().pixels.get8(30, 30);
    // Half white, half the green around it.
    assert!(
        (150..190).contains(&p[0]) && (180..215).contains(&p[1]),
        "{p:?}"
    );
}

/// Fine noise in 0..1 that repeats for the same pixel.
fn noise(x: i32, y: i32) -> f32 {
    let mut n = (x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263)) as u32;
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    ((n ^ (n >> 16)) & 0xffff) as f32 / 65_535.0
}

/// How much neighbouring pixels differ: the fine grain.
fn roughness(doc: &Document, id: LayerId, x0: i32, y0: i32, x1: i32, y1: i32) -> f32 {
    let layer = doc.layer(id).unwrap();
    let mut sum = 0.0;
    for y in y0..y1 {
        for x in x0..x1 {
            let (a, b) = (layer.pixel8(x, y)[1], layer.pixel8(x + 1, y)[1]);
            sum += f32::from(a.abs_diff(b));
        }
    }
    sum / ((x1 - x0) * (y1 - y0)) as f32
}

#[test]
fn the_corner_of_a_straightened_picture_keeps_the_grain_of_the_picture() {
    // At KEEP_GRAIN 0.5 the ratio below was 0.83; at 0.9 it is 0.90.
    use photogon_core::text::FontLibrary;
    use photogon_core::transform::{TurnedCrop, crop_turned};
    let grain = |x, y| {
        let v = (80.0 + noise(x, y) * 40.0 + noise(x / 3, y / 3) * 60.0) as u8;
        [40, v, 40, 255]
    };
    let (mut doc, id) = picture(640, 420, grain);
    let turned = TurnedCrop {
        centre: (320.0, 210.0),
        size: (640, 420),
        angle: (-5.3f64).to_radians(),
    };
    let mut fonts = FontLibrary::new(Vec::new());
    assert!(crop_turned(&mut doc, turned, true, true, &mut fonts));
    let outside = roughness(&doc, id, 100, 100, 500, 160);
    let inside = roughness(&doc, id, 4, 410, 100, 417);
    assert!(
        inside > outside * 0.86,
        "grain: {inside:.1} in the filled corner against {outside:.1} in the picture"
    );
}
