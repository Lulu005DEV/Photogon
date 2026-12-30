//! 0.3 Phase 18: Merge to HDR Pro on made-up photos of a scene whose light is
//! known.

#![allow(clippy::unwrap_used)]

use photogon_core::depth::Depth;
use photogon_core::stacking::{HdrMerge, Shot, merge_hdr};
use photogon_core::text::FontLibrary;
use photogon_core::transfer::srgb_to_linear;
use photogon_core::{Document, IRect};

const W: i32 = 240;
const H: i32 = 160;

/// Light from 0.002 at the left to 8 at the right, with some texture.
fn light(x: i32, y: i32) -> f32 {
    let t = x as f32 / W as f32;
    let speck = 1.0 + 0.15 * (((x / 5 * 7 + y / 4 * 13) % 9) as f32 / 8.0 - 0.5);
    0.002 * (4000f32).powf(t) * speck
}

/// What a camera with a curve of its own makes of it.
fn photo(seconds: f32, box_at: i32) -> Document {
    let mut d = Document::new(W as u32, H as u32, Some([0, 0, 0, 255]));
    let px: Vec<[u8; 4]> = (0..W * H)
        .map(|i| {
            let (x, y) = (i % W, i / W);
            let inside = (box_at..box_at + 26).contains(&x) && (60..90).contains(&y);
            let l = if inside { 0.9 } else { light(x, y) } * seconds;
            // Steeper in the middle than sRGB, with a shoulder.
            let v = (l / (l + 0.35)).powf(0.62) * 1.12;
            let v = (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            [v, v, v, 255]
        })
        .collect();
    d.active_layer_mut()
        .unwrap()
        .write_canvas8(IRect::new(0, 0, W, H), &px);
    d
}

fn shots(boxes: [i32; 3], known: bool) -> Vec<Shot> {
    let seconds = [0.125, 1.0, 8.0];
    (0..3)
        .map(|i| Shot {
            name: format!("{i}.jpg"),
            doc: photo(seconds[i], boxes[i]),
            light: known.then(|| f64::from(seconds[i])),
            straight: false,
        })
        .collect()
}

fn merged(shots: &[Shot], ghosts: bool) -> (Document, Vec<String>) {
    let how = HdrMerge {
        align: false,
        ghosts,
        base: Some(1),
    };
    merge_hdr(shots, &how, &mut FontLibrary::new(Vec::new())).unwrap()
}

fn lit(d: &Document, x: i32, y: i32) -> f32 {
    srgb_to_linear(d.active_layer().unwrap().pixels.get(x, y)[1])
}

#[test]
fn the_light_of_the_scene_comes_back() {
    let (d, notes) = merged(&shots([-99, -99, -99], true), false);
    assert_eq!(d.depth, Depth::Float);
    assert!(notes.is_empty(), "{notes:?}");
    // Against the light at one place, over 10 stops.
    let scale = lit(&d, 120, 20) / light(120, 20);
    for x in [24, 60, 90, 150, 180, 205] {
        let off = (lit(&d, x, 20) / light(x, 20) / scale).log2().abs();
        assert!(off < 0.35, "at {x} by {off} stops");
    }
    assert!(lit(&d, 215, 20) > 2.0, "brighter than white");
}

#[test]
fn exposures_that_are_not_known_are_worked_out() {
    let mut mixed = shots([-99, -99, -99], false);
    mixed.rotate_left(1);
    let (d, notes) = merged(&mixed, false);
    assert_eq!(notes.len(), 1);
    let (a, b) = (
        lit(&d, 60, 20) / lit(&d, 150, 20),
        light(60, 20) / light(150, 20),
    );
    assert!((a / b).log2().abs() < 1.2, "{a} {b}");
}

#[test]
fn what_moved_is_taken_from_one_picture() {
    let moving = shots([20, 60, 100], true);
    let clean = merged(&shots([60, 60, 60], true), false).0;
    let ghostly = merged(&moving, false).0;
    let freed = merged(&moving, true).0;
    let off = |d: &Document| {
        let mut most = 0.0f32;
        for (x, y) in [(33, 75), (72, 75), (112, 75), (30, 62), (120, 85)] {
            most = most.max((lit(d, x, y) / lit(&clean, x, y)).log2().abs());
        }
        most
    };
    assert!(off(&ghostly) > 0.6, "{}", off(&ghostly));
    assert!(off(&freed) < 0.35, "{}", off(&freed));
}
