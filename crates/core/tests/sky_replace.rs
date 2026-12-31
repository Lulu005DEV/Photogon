//! Sky Replacement (basic) on a synthetic landscape.

#![allow(clippy::unwrap_used)]

use photogon_core::composite::flatten;
use photogon_core::segment::{
    Image, SkyPreset, SkySettings, find_sky, refine_sky, render_preset, replace_found_sky,
};
use photogon_core::{Document, LayerId};

const W: u32 = 80;
const H: u32 = 60;
const HORIZON: i32 = 30;

/// Smooth blue sky above a noisy dark-green field.
fn landscape() -> Document {
    let mut doc = Document::new(W, H, Some([255; 4]));
    let layer = doc.active_layer_mut().unwrap();
    for y in 0..H as i32 {
        for x in 0..W as i32 {
            let px = if y < HORIZON {
                [90, 140, 220, 255]
            } else {
                let n = ((x * 37 + y * 91) % 23) as u8 * 3;
                [20 + n, 70 + n, 25, 255]
            };
            layer.pixels.set8(x, y, px);
        }
    }
    doc
}

fn only_ground() -> Document {
    let mut doc = landscape();
    let layer = doc.active_layer_mut().unwrap();
    for y in 0..HORIZON {
        for x in 0..W as i32 {
            layer.pixels.set8(x, y, [40, 90, 30, 255]);
        }
    }
    doc
}

fn rgb(doc: &Document, x: usize, y: usize) -> [u8; 3] {
    let p = flatten(doc)[y * W as usize + x];
    [p[0], p[1], p[2]]
}

fn sunset() -> Image {
    render_preset(SkyPreset::Sunset, 160, 90)
}

/// What the dialog does: finds the sky and puts `sky` over it.
fn replace_sky(doc: &mut Document, sky: &Image, s: &SkySettings) -> Option<LayerId> {
    let picture = Image::from_doc(doc, doc.canvas());
    let mut found = find_sky(&picture)?;
    refine_sky(&mut found, &picture);
    replace_found_sky(doc, sky, s, &found)
}

#[test]
fn the_sky_is_replaced_and_the_ground_is_left_alone() {
    let mut doc = landscape();
    let before = rgb(&doc, 40, 50);
    let layers = doc.layers().count();
    let id = replace_sky(&mut doc, &sunset(), &SkySettings::default()).unwrap();
    assert_eq!(doc.layers().count(), layers + 1);
    assert!(doc.layer(id).unwrap().mask.is_some());
    assert_eq!(doc.active, Some(id));
    let sky = rgb(&doc, 40, 4);
    assert!(
        sky[0] < 90 && sky[2] > 100 && sky != [90, 140, 220],
        "{sky:?}"
    );
    assert_eq!(rgb(&doc, 40, 50), before, "the ground must not change");
    // Near the horizon the sunset is warm: red beats blue.
    let low = rgb(&doc, 40, HORIZON as usize - 5);
    assert!(low[0] > low[2], "{low:?}");
}

#[test]
fn a_picture_without_sky_is_refused_and_left_alone() {
    let mut doc = only_ground();
    let layers = doc.layers().count();
    assert!(replace_sky(&mut doc, &sunset(), &SkySettings::default()).is_none());
    assert_eq!(doc.layers().count(), layers);
}

/// The last row at which the new sky is more than half there.
fn last_row(doc: &Document, id: photogon_core::LayerId) -> usize {
    let values = doc
        .layer(id)
        .unwrap()
        .mask_values(Some(doc.canvas()), doc.canvas())
        .unwrap();
    (0..H as usize)
        .rev()
        .find(|&y| values[y * W as usize + 40] >= 128)
        .unwrap()
}

#[test]
fn shifting_the_edge_moves_where_the_new_sky_stops() {
    let edge = |shift: f32| {
        let mut doc = landscape();
        let settings = SkySettings {
            shift_edge: shift,
            fade: 0.0,
            ..SkySettings::default()
        };
        let id = replace_sky(&mut doc, &sunset(), &settings).unwrap();
        last_row(&doc, id)
    };
    let (shrunk, plain, grown) = (edge(-4.0), edge(0.0), edge(4.0));
    assert!(shrunk + 2 < plain, "{shrunk} {plain}");
    assert!(grown > plain + 2, "{grown} {plain}");
}

#[test]
fn brightness_and_fade_change_the_result() {
    let render = |s: SkySettings| {
        let mut doc = landscape();
        replace_sky(&mut doc, &sunset(), &s).unwrap();
        doc
    };
    let normal = render(SkySettings::default());
    let dark = render(SkySettings {
        brightness: -1.0,
        ..SkySettings::default()
    });
    let sum = |d: &Document| rgb(d, 40, 5).iter().map(|&v| u32::from(v)).sum::<u32>();
    assert!(
        sum(&dark) * 10 < sum(&normal) * 7,
        "{} {}",
        sum(&dark),
        sum(&normal)
    );
    // With a soft edge the pixel just above the horizon is a mix of old and new.
    let soft = render(SkySettings {
        fade: 8.0,
        ..SkySettings::default()
    });
    let at = (HORIZON - 1) as usize;
    assert_ne!(rgb(&soft, 40, at), rgb(&normal, 40, at));
}

#[test]
fn a_larger_or_flipped_sky_differs_from_the_plain_one() {
    let render = |s: SkySettings| {
        let mut doc = landscape();
        replace_sky(&mut doc, &render_preset(SkyPreset::Clear, 160, 90), &s).unwrap();
        flatten(&doc)
    };
    let plain = render(SkySettings::default());
    let big = render(SkySettings {
        scale: 2.5,
        ..SkySettings::default()
    });
    let flipped = render(SkySettings {
        flip: true,
        ..SkySettings::default()
    });
    assert_ne!(plain, big);
    assert_ne!(plain, flipped);
}

#[test]
fn a_narrow_gap_between_two_objects_is_taken_with_the_sky() {
    let mut doc = landscape();
    let layer = doc.active_layer_mut().unwrap();
    // Two dark posts standing in the sky, three pixels apart.
    for y in 6..HORIZON {
        for x in (20..26).chain(29..35) {
            layer.pixels.set8(x, y, [40, 30, 20, 255]);
        }
    }
    let id = replace_sky(&mut doc, &sunset(), &SkySettings::default()).unwrap();
    let values = doc
        .layer(id)
        .unwrap()
        .mask_values(Some(doc.canvas()), doc.canvas())
        .unwrap();
    let at = |x: usize, y: usize| values[y * W as usize + x];
    assert!(at(27, 20) >= 128, "the gap stayed: {}", at(27, 20));
    assert!(at(22, 20) < 128, "the post was taken: {}", at(22, 20));
}

#[test]
fn pale_stripes_under_the_sky_are_not_mistaken_for_more_sky() {
    let mut doc = landscape();
    let layer = doc.active_layer_mut().unwrap();
    for y in HORIZON..HORIZON + 14 {
        for x in 50..70 {
            let v = if (x + y) / 2 % 2 == 0 { 235 } else { 10 };
            layer.pixels.set8(x, y, [v, v, v, 255]);
        }
    }
    let id = replace_sky(&mut doc, &sunset(), &SkySettings::default()).unwrap();
    let values = doc
        .layer(id)
        .unwrap()
        .mask_values(Some(doc.canvas()), doc.canvas())
        .unwrap();
    let inside = (HORIZON + 4..HORIZON + 14).flat_map(|y| (52..68).map(move |x| (x, y)));
    let taken = inside
        .filter(|&(x, y)| values[y as usize * W as usize + x as usize] >= 128)
        .count();
    assert!(taken < 8, "{taken} stripe pixels were taken as sky");
}
