//! Content-Aware Scale by seam carving.

#![allow(clippy::unwrap_used)]

use photogon_core::doc::ChannelId;
use photogon_core::select::{self, SelectOp};
use photogon_core::transform::{Carving, scale_content, seam_resize};
use photogon_core::{Document, IRect, LayerId};

const BG: [f32; 4] = [0.8, 0.8, 0.8, 1.0];
const DARK: [f32; 4] = [0.1, 0.1, 0.1, 1.0];
const NEAR: [f32; 4] = [0.78, 0.8, 0.8, 1.0];

/// A flat picture with a square of `colour` at (`x`, `y`).
fn picture(w: usize, h: usize, at: (usize, usize), size: usize, colour: [f32; 4]) -> Vec<[f32; 4]> {
    (0..w * h)
        .map(|i| {
            let (x, y) = (i % w, i / w);
            let inside = (at.0..at.0 + size).contains(&x) && (at.1..at.1 + size).contains(&y);
            if inside { colour } else { BG }
        })
        .collect()
}

fn count(p: &[[f32; 4]], colour: [f32; 4]) -> usize {
    p.iter()
        .filter(|v| (0..3).all(|i| (v[i] - colour[i]).abs() < 0.02))
        .count()
}

#[test]
fn narrowing_removes_flat_areas_and_keeps_the_subject_whole() {
    let img = picture(80, 30, (30, 10), 10, DARK);
    let out = seam_resize(&img, 80, 30, None, 50, 30).unwrap();
    assert_eq!(out.len(), 50 * 30);
    assert_eq!(count(&out, DARK), 100, "the square lost nothing");
}

#[test]
fn widening_copies_flat_areas_and_keeps_the_subject_whole() {
    let img = picture(50, 30, (20, 10), 10, DARK);
    let out = seam_resize(&img, 50, 30, None, 80, 30).unwrap();
    assert_eq!(out.len(), 80 * 30);
    assert_eq!(count(&out, DARK), 100);
}

#[test]
fn height_works_the_same_way() {
    let img = picture(40, 80, (15, 30), 10, DARK);
    let out = seam_resize(&img, 40, 80, None, 40, 50).unwrap();
    assert_eq!(out.len(), 40 * 50);
    assert_eq!(count(&out, DARK), 100);
    let both = seam_resize(&img, 40, 80, None, 30, 60).unwrap();
    assert_eq!(both.len(), 30 * 60);
    assert_eq!(count(&both, DARK), 100);
}

#[test]
fn protected_pixels_survive_even_when_they_look_boring() {
    // A busy background around a smooth square: seams would rather go
    // through the square, where nothing changes.
    let flat = [0.5, 0.2, 0.2, 1.0];
    // Noise: every pixel differs from its neighbours.
    let busy = |x: usize, y: usize| {
        0.05 + 0.9 * (((x * 73_856_093) ^ (y * 19_349_663)) % 251) as f32 / 251.0
    };
    let img: Vec<[f32; 4]> = (0..80 * 30)
        .map(|i| {
            let (x, y) = (i % 80, i / 80);
            if (30..40).contains(&x) && (10..20).contains(&y) {
                flat
            } else {
                let v = busy(x, y);
                [v, v, v, 1.0]
            }
        })
        .collect();
    let mut keep = vec![false; 80 * 30];
    for y in 10..20 {
        for x in 30..40 {
            keep[y * 80 + x] = true;
        }
    }
    let spared = seam_resize(&img, 80, 30, Some(&keep), 60, 30).unwrap();
    assert_eq!(count(&spared, flat), 100);
    let free = seam_resize(&img, 80, 30, None, 60, 30).unwrap();
    assert!(count(&free, flat) < 100, "without protection it is carved");
}

#[test]
fn sizes_that_cannot_work_are_refused() {
    let img = picture(10, 10, (2, 2), 3, DARK);
    assert!(seam_resize(&img, 10, 10, None, 1, 10).is_none());
    assert!(seam_resize(&img, 10, 10, None, 10, 0).is_none());
    assert!(seam_resize(&img, 11, 10, None, 10, 10).is_none());
    assert!(seam_resize(&img, 10, 10, None, 10, 10).is_some());
}

/// A picture with a square of its own at 35, 15 and a channel that marks it.
fn with_channel() -> (Document, LayerId, ChannelId) {
    let mut d = Document::new(100, 60, None);
    let id = d.active.unwrap();
    let data: Vec<[f32; 4]> = picture(60, 30, (25, 10), 10, NEAR);
    d.layer_mut(id)
        .unwrap()
        .write_canvas(IRect::new(10, 5, 60, 30), &data);
    let mark = select::rectangle(IRect::new(35, 15, 10, 10), d.canvas());
    select::apply(&mut d, mark, SelectOp::Replace, 0.0);
    let channel = d.save_selection(None, SelectOp::Replace).unwrap();
    d.selection = None;
    (d, id, channel)
}

fn whole(d: &Document, id: LayerId, to: IRect) -> usize {
    let layer = d.layer(id).unwrap();
    let same = |p: &&[f32; 4]| (0..3).all(|i| (p[i] - NEAR[i]).abs() < 0.02);
    layer.read_canvas(to).iter().filter(same).count()
}

#[test]
fn a_layer_is_scaled_in_place_and_a_channel_protects() {
    let (mut d, id, square) = with_channel();
    let to = IRect::new(10, 5, 40, 30);
    let how = Carving {
        protect: Some(square),
        ..Carving::default()
    };
    assert!(scale_content(&mut d, id, to, &how, false));
    assert_eq!(d.layer(id).unwrap().pixel_bounds(), to);
    assert_eq!(whole(&d, id, to), 100, "the protected square is whole");
    // Sizes that cannot be are refused.
    let none = IRect::new(10, 5, 1, 30);
    assert!(!scale_content(&mut d, id, none, &how, false));
}

#[test]
fn the_amount_mixes_carving_with_plain_scaling() {
    let (d, id, square) = with_channel();
    let to = IRect::new(20, 5, 30, 30);
    let run = |amount: f64| {
        let mut d = d.clone();
        let how = Carving {
            amount,
            protect: Some(square),
            skin: false,
        };
        assert!(scale_content(&mut d, id, to, &how, false));
        assert_eq!(d.layer(id).unwrap().pixel_bounds(), to);
        whole(&d, id, to)
    };
    let (plain, half, all) = (run(0.0), run(0.5), run(1.0));
    assert!(plain < 80, "scaled to half its width: {plain}");
    assert!(plain < half && half < all, "{plain} {half} {all}");
    assert_eq!(all, 100);
}

#[test]
fn only_what_is_selected_is_scaled() {
    let (mut d, id, _) = with_channel();
    let before = d.layer(id).unwrap().pixels.get8(60, 20);
    let area = IRect::new(10, 5, 40, 30);
    let mark = select::rectangle(area, d.canvas());
    select::apply(&mut d, mark, SelectOp::Replace, 0.0);
    let to = IRect::new(10, 5, 30, 30);
    let how = Carving::default();
    assert!(scale_content(&mut d, id, to, &how, false));
    let layer = d.layer(id).unwrap();
    assert_eq!(layer.pixels.get8(60, 20), before);
    assert_eq!(layer.pixels.get8(45, 20)[3], 0, "it left a gap");
    let sel = d.selection.as_ref().unwrap();
    assert_eq!((sel.get(20, 20), sel.get(45, 20)), (255, 0));
}

#[test]
fn skin_is_spared_and_a_quick_look_has_the_same_size() {
    let mut d = Document::new(500, 100, None);
    let id = d.active.unwrap();
    // A plain face between two busy walls.
    let px: Vec<[u8; 4]> = (0..500 * 100)
        .map(|i| {
            let x = i % 500;
            if (200..300).contains(&x) {
                [224, 172, 140, 255]
            } else {
                let v = ((i * 7919) % 97) as u8;
                [v, 120, 200 - v, 255]
            }
        })
        .collect();
    let canvas = d.canvas();
    d.layer_mut(id).unwrap().write_canvas8(canvas, &px);
    let to = IRect::new(0, 0, 400, 100);
    let face = |skin: bool, quick: bool| {
        let mut d = d.clone();
        let how = Carving {
            skin,
            ..Carving::default()
        };
        assert!(scale_content(&mut d, id, to, &how, quick));
        let layer = d.layer(id).unwrap();
        assert_eq!(layer.pixel_bounds(), to);
        let row: Vec<_> = (0..400).map(|x| layer.pixels.get8(x, 50)).collect();
        row.iter().filter(|p| p[0].abs_diff(224) < 12).count()
    };
    assert!(
        face(false, false) < 20,
        "without it the plain part goes first"
    );
    assert_eq!(face(true, false), 100);
    assert!(face(true, true).abs_diff(100) < 6);
}
