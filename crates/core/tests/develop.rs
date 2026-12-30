//! Camera Raw: what the settings do to a picture, measured.

#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use photogon_core::develop::*;
use photogon_core::{Document, IRect, Layer, LayerId};

/// Grays from black to white across, and colors below.
fn chart() -> Vec<[f32; 4]> {
    (0..200 * 120)
        .map(|i| {
            let (x, y) = (i % 200, i / 200);
            let t = x as f32 / 199.0;
            match y / 40 {
                0 => [t, t, t, 1.0],
                1 => [t, 1.0 - t, 0.3, 1.0],
                _ => [0.8, 0.2 + 0.6 * t, 0.1, 1.0],
            }
        })
        .collect()
}

fn made(d: &Develop, px: &[[f32; 4]]) -> Block {
    let s = Arc::new(Source::from_layer(200, 120, px));
    Plan::new(&s, d, &mut Repaired::default()).whole()
}

fn set(list: &[(usize, f32)]) -> Develop {
    let mut d = Develop::default();
    list.iter().for_each(|(i, v)| d.knobs.0[*i] = *v);
    d
}

fn at(b: &Block, x: usize, y: usize) -> [f32; 4] {
    b.px[y * b.w + x]
}

#[test]
fn nothing_set_gives_the_picture_back() {
    let px = chart();
    let out = made(&Develop::default(), &px);
    let far = out.px.iter().zip(&px);
    let far = far.flat_map(|(a, b)| (0..4).map(move |k| (a[k] - b[k]).abs()));
    let most = far.fold(0.0, f32::max);
    assert!(most < 1.5 / 255.0, "{most}");
}

#[test]
fn one_stop_doubles_the_light() {
    let out = made(&set(&[(knobs::EXPOSURE, 1.0)]), &chart());
    let light = decode(at(&out, 60, 10)[0]);
    let was = decode(60.0 / 199.0);
    assert!((light / was - 2.0).abs() < 0.02, "{}", light / was);
}

#[test]
fn the_regions_of_light_work_where_they_should() {
    let px = chart();
    let plain = |x: usize| at(&made(&Develop::default(), &px), x, 10)[0];
    let with = |k: usize, v: f32, x: usize| at(&made(&set(&[(k, v)]), &px), x, 10)[0];
    assert!(with(knobs::SHADOWS, 80.0, 30) > plain(30) + 0.04);
    assert!((with(knobs::SHADOWS, 80.0, 180) - plain(180)).abs() < 0.02);
    assert!(with(knobs::HIGHLIGHTS, -80.0, 170) < plain(170) - 0.04);
    assert!((with(knobs::HIGHLIGHTS, -80.0, 30) - plain(30)).abs() < 0.02);
}

#[test]
fn saturation_at_the_bottom_is_gray_and_the_mixer_takes_one_color() {
    let out = made(&set(&[(knobs::SATURATION, -100.0)]), &chart());
    let p = at(&out, 40, 60);
    assert!(
        (p[0] - p[1]).abs() < 0.01 && (p[1] - p[2]).abs() < 0.01,
        "{p:?}"
    );
    let mut d = Develop::default();
    d.mixer[3][1] = -100.0;
    let out = made(&d, &chart());
    let (green, orange) = (at(&out, 5, 60), at(&out, 60, 100));
    assert!((green[1] - green[0]).abs() < 0.12, "{green:?}");
    let was = chart()[100 * 200 + 60];
    assert!(
        (0..3).all(|k| (orange[k] - was[k]).abs() < 0.01),
        "{orange:?}"
    );
}

#[test]
fn a_mask_changes_only_its_own_part() {
    let mut m = Mask::new(
        "Mask 1".into(),
        Shape::Linear {
            from: [0.45, 0.5],
            to: [0.55, 0.5],
        },
    );
    m.knobs.0[knobs::EXPOSURE] = -2.0;
    let d = Develop {
        masks: vec![m],
        ..Develop::default()
    };
    let out = made(&d, &chart());
    let (left, right) = (at(&out, 60, 10)[0], at(&out, 150, 10)[0]);
    assert!((decode(left) / decode(60.0 / 199.0) - 0.25).abs() < 0.03);
    assert!((right - 150.0 / 199.0).abs() < 0.01);
}

#[test]
fn parts_make_the_same_picture_as_the_whole() {
    let mut d = set(&[
        (knobs::CLARITY, 40.0),
        (knobs::TEXTURE, 50.0),
        (knobs::DEHAZE, 30.0),
    ]);
    d.sharpen[0] = 80.0;
    d.noise[0] = 40.0;
    d.vignette[0] = -50.0;
    d.grain[0] = 30.0;
    let s = Arc::new(Source::from_layer(200, 120, &chart()));
    let plan = Plan::new(&s, &d, &mut Repaired::default());
    let whole = plan.whole();
    let part = plan.render(IRect::new(70, 30, 50, 40), 1.0);
    for (x, y) in [(0, 0), (49, 39), (20, 11)] {
        let (a, b) = (at(&whole, 70 + x, 30 + y), at(&part, x, y));
        assert!(
            (0..3).all(|k| (a[k] - b[k]).abs() < 2e-3),
            "{x} {y}: {a:?} {b:?}"
        );
    }
}

fn spotted() -> (Document, LayerId) {
    let mut doc = Document::new(200, 120, None);
    let mut l = Layer::raster(doc.allocate_id(), "Sky");
    let px: Vec<[u8; 4]> = (0..200 * 120)
        .map(|i| {
            let (x, y) = (i % 200, i / 200);
            let spot = (x - 100i32).pow(2) + (y - 60i32).pow(2) < 36;
            if spot {
                [20, 20, 20, 255]
            } else {
                [100 + (x / 4) as u8, 150, 200, 255]
            }
        })
        .collect();
    l.write_canvas8(doc.canvas(), &px);
    let id = doc.insert_top(l);
    doc.active = Some(id);
    (doc, id)
}

#[test]
fn healing_takes_a_spot_away() {
    let (mut doc, id) = spotted();
    let d = Develop {
        repairs: vec![Repair {
            kind: RepairKind::Heal,
            points: vec![[0.5, 0.5]],
            size: 0.05,
            feather: 30.0,
            opacity: 100.0,
            from: None,
        }],
        ..Develop::default()
    };
    assert!(apply_to_layer(&mut doc, id, &d));
    let p = doc.layer(id).unwrap().pixels.get8(100, 60);
    assert!(p[0].abs_diff(125) < 6 && p[1].abs_diff(150) < 5, "{p:?}");
}

#[test]
fn it_is_a_smart_filter_that_a_project_keeps() {
    let (mut doc, id) = spotted();
    assert!(doc.convert_to_smart(id));
    let d = set(&[(knobs::EXPOSURE, -1.0), (knobs::VIBRANCE, 20.0)]);
    assert!(doc.add_smart_filter(id, d.clone()));
    let bytes = photogon_core::io::project::to_bytes(&doc).unwrap();
    let back = photogon_core::io::project::from_bytes(&bytes).unwrap().doc;
    let photogon_core::LayerKind::Smart(s) = &back.layer(id).unwrap().props.kind else {
        panic!("no smart object");
    };
    assert_eq!(s.filters[0].work, d.into());
    let p = |doc: &Document| doc.layer(id).unwrap().pixels.get8(10, 10);
    assert_eq!(p(&doc), p(&back));
    assert!(p(&doc)[1] < 120, "{:?}", p(&doc));
}

#[test]
fn a_crop_cuts_and_turns() {
    let d = Develop {
        crop: Some(Crop {
            edges: [0.25, 0.25, 0.75, 0.75],
            angle: 90.0,
        }),
        ..Develop::default()
    };
    let out = made(&d, &chart());
    assert_eq!((out.w, out.h), (100, 60));
}

#[test]
fn the_dropper_makes_a_place_gray_and_auto_uses_the_range() {
    // A gray wall in warm light, and a dark picture.
    let mut px = vec![[0.56, 0.5, 0.43, 1.0]; 64 * 64];
    px.iter_mut()
        .enumerate()
        .for_each(|(i, p)| (0..3).for_each(|k| p[k] *= 0.3 + 0.7 * (i % 64) as f32 / 63.0));
    let source = std::sync::Arc::new(Source::from_layer(64, 64, &px));
    let d = photogon_core::develop::balanced(&source, &Develop::default(), [0.5, 0.5]);
    let out = Plan::new(&source, &d, &mut Repaired::default()).whole();
    let p = out.px[32 * 64 + 32];
    assert!(
        (p[0] - p[1]).abs() < 0.02 && (p[1] - p[2]).abs() < 0.02,
        "{p:?}"
    );
    let dark: Vec<[f32; 4]> = px
        .iter()
        .map(|p| [p[0] * 0.3, p[1] * 0.3, p[2] * 0.3, 1.0])
        .collect();
    let source = std::sync::Arc::new(Source::from_layer(64, 64, &dark));
    let a = photogon_core::develop::auto(&source, &Develop::default());
    assert!(a.knobs.0[0] > 0.3, "{:?}", a.knobs);
    assert_eq!(
        a,
        photogon_core::develop::auto(&source, &a),
        "again changes nothing"
    );
}
