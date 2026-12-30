//! 0.3 Phase 18: Content-Aware Fill with a sampling area and changed pieces.

#![allow(clippy::unwrap_used)]

use photogon_core::composite::render_look;
use photogon_core::mode::ModeRequest;
use photogon_core::paint::{Adapt, FillTo, Refill, Rotation, refill};
use photogon_core::{Document, IRect, Plane};

fn picture(f: impl Fn(i32, i32) -> [u8; 4]) -> Document {
    let mut d = Document::new(160, 120, Some([0; 4]));
    let px: Vec<[u8; 4]> = (0..160 * 120).map(|i| f(i % 160, i / 160)).collect();
    let layer = d.active_layer_mut().unwrap();
    layer.write_canvas8(IRect::new(0, 0, 160, 120), &px);
    d
}

fn area(rect: IRect) -> Plane<u8> {
    let mut p = Plane::new(0);
    p.write_rect(rect, &vec![255; rect.area()]);
    p
}

const HOLE: IRect = IRect {
    x: 66,
    y: 46,
    w: 28,
    h: 28,
};

fn filled(d: &Document, sample: Option<IRect>, how: Refill) -> impl Fn(i32, i32) -> [f32; 4] {
    let sample = sample.map(area);
    let out = refill(
        d,
        d.active.unwrap(),
        &area(HOLE),
        sample.as_ref(),
        &how,
        None,
    )
    .unwrap();
    move |x, y| {
        let i = (y - out.rect.y) * out.rect.w + x - out.rect.x;
        assert!(out.cover[i as usize] > 0);
        out.px[i as usize]
    }
}

/// Red speckles at the left, blue ones at the right, gray between them.
fn two_sides(x: i32, y: i32) -> [u8; 4] {
    let speck = (((x * 7 + y * 13) % 11) * 8) as u8;
    match x {
        0..50 => [150 + speck, 40, 40, 255],
        110.. => [40, 40, 150 + speck, 255],
        _ => [120, 120, 120, 255],
    }
}

#[test]
fn pieces_come_from_the_sampling_area_only() {
    let d = picture(two_sides);
    let how = Refill {
        color: Adapt::None,
        ..Refill::default()
    };
    let at = filled(&d, Some(IRect::new(0, 0, 48, 120)), how);
    let p = at(80, 60);
    assert!(p[0] > 0.5 && p[2] < 0.2, "red: {p:?}");
    let at = filled(&d, Some(IRect::new(112, 0, 48, 120)), how);
    let p = at(80, 60);
    assert!(p[2] > 0.5 && p[0] < 0.2, "blue: {p:?}");
}

#[test]
fn a_slope_runs_on_when_colors_adapt() {
    // Light at the left and dark at the right.
    let d = picture(|x, y| {
        let v = 230 - x - ((x * 5 + y * 3) % 7) * 2;
        [v as u8, v as u8, v as u8, 255]
    });
    let how = |color| Refill {
        color,
        ..Refill::default()
    };
    // Only the light end may be copied.
    let from = Some(IRect::new(0, 0, 40, 120));
    let want = (230.0 - 80.0 - 6.0) / 255.0;
    let off = |color| (filled(&d, from, how(color))(80, 60)[0] - want).abs();
    assert!(off(Adapt::VeryHigh) < 0.06, "{}", off(Adapt::VeryHigh));
    assert!(off(Adapt::None) > 0.12, "{}", off(Adapt::None));
}

#[test]
fn turned_pieces_continue_what_only_lies_across() {
    // Stripes that lie at the left edge and stand everywhere else.
    let d = picture(|x, y| {
        let across = x < 44;
        let on = if across { y } else { x } % 12 < 6;
        let v = if on { 220 } else { 30 };
        [v, v, v, 255]
    });
    let how = |rotation| Refill {
        color: Adapt::None,
        rotation,
        ..Refill::default()
    };
    let from = Some(IRect::new(0, 0, 44, 120));
    let wrong = |rotation| {
        let at = filled(&d, from, how(rotation));
        let all = (HOLE.x + 4..HOLE.right() - 4).flat_map(|x| (50..70).map(move |y| (x, y)));
        let bad = |(x, y): &(i32, i32)| (at(*x, *y)[0] > 0.5) != (x % 12 < 6);
        all.filter(bad).count()
    };
    let (plain, turned) = (wrong(Rotation::None), wrong(Rotation::High));
    assert!(turned * 4 < plain && turned < 60, "{turned} of {plain}");
}

#[test]
fn every_color_mode_is_filled_with_what_is_around() {
    for mode in [ModeRequest::Cmyk, ModeRequest::Lab] {
        let mut d = picture(|x, y| {
            let v = ((x * 5 + y * 3) % 7) as u8 * 3;
            [90 + v, 60 + v, 30 + v, 255]
        });
        d.convert_mode(&mode).unwrap();
        let id = d.active.unwrap();
        for all_layers in [false, true] {
            let how = Refill {
                all_layers,
                ..Refill::default()
            };
            let made = refill(&d, id, &area(HOLE), None, &how, None).unwrap();
            let middle = HOLE.inflate(-6);
            let mean = |doc: &Document, r: IRect| {
                let px = render_look(doc, r);
                [0, 1, 2].map(|c| px.iter().map(|p| p[c]).sum::<f32>() / px.len() as f32)
            };
            let around = mean(&d, IRect::new(4, 4, 40, 40));
            let mut with = d.clone();
            made.put(&mut with, id, FillTo::NewLayer).unwrap();
            let new = mean(&with, middle);
            for c in 0..3 {
                assert!(
                    (new[c] - around[c]).abs() < 0.03,
                    "{mode:?}: {new:?}, {around:?}"
                );
            }
        }
    }
}
