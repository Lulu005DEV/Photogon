#![allow(clippy::unwrap_used)]

use super::super::apply::Plan;
use super::super::{Filter, Image, sharpen};
use super::*;
use crate::color::WHITE;

/// Hard edges, noise, a line along the edge and a clear corner.
fn picture() -> Document {
    let mut doc = Document::new(733, 541, Some(WHITE));
    let id = doc.active.unwrap();
    let mut n = 7u32;
    doc.layer_mut(id)
        .unwrap()
        .pixels
        .update_rect(IRect::new(0, 0, 733, 541), |x, y, _| {
            n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let grain = (n >> 24) as f32 / 255.0;
            if x < 90 && y < 70 {
                return [0.0; 4];
            }
            if x == 732 || y == 540 {
                return [0.0, 0.0, 0.0, 1.0];
            }
            let on = f32::from(u8::from((x / 60 + y / 90) % 2 == 0));
            [on, 1.0 - on, grain, 1.0]
        });
    doc
}

fn both_ways(radius: f32) -> (Vec<Px>, Vec<Px>) {
    let mut doc = picture();
    let id = doc.active.unwrap();
    let filter = Filter::GaussianBlur { radius };
    let plan = Plan {
        reach: filter.reach(),
        fills: false,
        spreads: filter.spreads(),
        only: None,
    };
    let work = Work::new(&doc, id, plan).unwrap();
    let canvas = doc.canvas();
    let read = work.source.read_canvas(canvas);
    let image = Image {
        rect: canvas,
        width: canvas.w as usize,
        height: canvas.h as usize,
        open: false,
        data: read.into_iter().map(premultiply).collect(),
    };
    let exact = sharpen::gaussian(&image, radius);
    gaussian(&mut doc, &work, radius);
    let made = doc.layer(id).unwrap().read_canvas(canvas);
    (exact, made.into_iter().map(premultiply).collect())
}

#[test]
fn cells_give_what_pixels_give() {
    for radius in [12.0, 16.0, 50.0, 130.0] {
        let (exact, made) = both_ways(radius);
        let apart = |(a, b): (&Px, &Px)| (0..4).map(|c| (a[c] - b[c]).abs()).fold(0.0, f32::max);
        let worst = exact.iter().zip(&made).map(apart).fold(0.0, f32::max);
        // About half a step more than the rounding to 8 bits.
        assert!(worst < 1.1 / 255.0, "{radius}: {}", worst * 255.0);
    }
}

#[test]
fn four_numbers_at_once_are_the_same_four() {
    let px: Vec<Px> = picture()
        .layer(crate::doc::LayerId(1))
        .map_or_else(Vec::new, |l| l.read_canvas(IRect::new(0, 0, 733, 541)));
    let made = super::super::blur4::four_means4(&px, 733, 541, 3.7);
    for c in 0..4 {
        let mut one: Vec<f32> = px.iter().map(|p| p[c]).collect();
        blur::four_means(&mut one, 733, 541, 3.7);
        let same = one.iter().zip(&made).all(|(a, b)| (a - b[c]).abs() < 1e-5);
        assert!(same && !one.is_empty(), "{c}");
    }
}

#[test]
fn only_what_is_selected_changes() {
    let mut doc = picture();
    let id = doc.active.unwrap();
    let before = doc.layer(id).unwrap().read_canvas8(doc.canvas());
    let area = IRect::new(200, 200, 150, 100);
    let mut selected = crate::tile::Plane::new(0);
    selected.write_rect(area, &vec![255; area.area()]);
    doc.selection = Some(selected);
    let done = super::super::apply_to_layer(&mut doc, id, Filter::GaussianBlur { radius: 40.0 });
    assert!(done);
    let after = doc.layer(id).unwrap().read_canvas8(doc.canvas());
    for (i, (a, b)) in before.iter().zip(&after).enumerate() {
        let (x, y) = (i as i32 % 733, i as i32 / 733);
        assert_eq!(a == b, !area.contains(x, y), "{x} {y}");
    }
}
