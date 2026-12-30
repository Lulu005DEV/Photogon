//! Background Eraser, Colour Replacement and Magic Eraser.

#![allow(clippy::unwrap_used)]

mod support_brush;

use photogon_core::blend::BlendMode;
use photogon_core::color::WHITE;
use photogon_core::paint::fill::FloodSettings;
use photogon_core::paint::{
    BrushSettings, Limits, Sampling, Similar, StrokeKit, StrokeMode, magic_erase,
};
use photogon_core::{Document, LayerId};
use support_brush::{brush, draw_with};

const RED: [u8; 4] = [200, 30, 30, 255];
const BLUE: [u8; 4] = [30, 30, 200, 255];

/// Left half red, right half blue.
fn two_colours() -> (Document, photogon_core::LayerId) {
    let mut doc = Document::new(60, 30, Some(WHITE));
    let id = doc.active.unwrap();
    let layer = doc.layer_mut(id).unwrap();
    for y in 0..30 {
        for x in 0..60 {
            layer.pixels.set8(x, y, if x < 30 { RED } else { BLUE });
        }
    }
    (doc, id)
}

fn px(doc: &Document, x: i32, y: i32) -> [u8; 4] {
    doc.active_layer().unwrap().pixels.get8(x, y)
}

fn similar(continuous: bool) -> StrokeKit {
    StrokeKit {
        similar: Some(Similar {
            tolerance: 0.1,
            sampling: if continuous {
                Sampling::Continuous
            } else {
                Sampling::Once
            },
            ..Similar::default()
        }),
        ..StrokeKit::default()
    }
}

#[test]
fn the_background_eraser_only_clears_colours_like_the_one_it_started_on() {
    let (mut doc, id) = two_colours();
    // Starts on red, then sweeps across the blue half too.
    draw_with(
        &mut doc,
        id,
        brush(20.0),
        similar(false),
        StrokeMode::Erase,
        &[(15.0, 15.0), (45.0, 15.0)],
    );
    assert_eq!(px(&doc, 15, 15)[3], 0, "red under the start is gone");
    assert_eq!(px(&doc, 45, 15), BLUE, "blue is left alone");
    assert_eq!(px(&doc, 15, 2), RED, "red out of the brush's reach stays");
}

#[test]
fn continuous_sampling_follows_the_colour_under_the_brush() {
    let (mut doc, id) = two_colours();
    draw_with(
        &mut doc,
        id,
        brush(10.0),
        similar(true),
        StrokeMode::Erase,
        &[(15.0, 15.0), (45.0, 15.0)],
    );
    assert_eq!(px(&doc, 15, 15)[3], 0);
    assert_eq!(px(&doc, 45, 15)[3], 0, "the sample moved on to blue");
}

#[test]
fn colour_replacement_keeps_the_lightness_and_only_changes_like_colours() {
    let (mut doc, id) = two_colours();
    let green = [40, 200, 40, 255];
    let settings = BrushSettings {
        blend: BlendMode::Color,
        ..brush(20.0)
    };
    draw_with(
        &mut doc,
        id,
        settings,
        similar(false),
        StrokeMode::Paint(green),
        &[(15.0, 15.0), (45.0, 15.0)],
    );
    let changed = px(&doc, 15, 15);
    assert!(
        changed[1] > changed[0] && changed[1] > changed[2],
        "red turned green: {changed:?}"
    );
    assert_eq!(px(&doc, 45, 15), BLUE, "blue was outside the tolerance");
}

#[test]
fn the_magic_eraser_clears_a_region_and_respects_contiguous() {
    let (mut doc, id) = two_colours();
    let layer = doc.layer_mut(id).unwrap();
    // A red island inside the blue half.
    layer.pixels.set8(50, 15, RED);
    let one = FloodSettings {
        tolerance: 10,
        contiguous: true,
        all_layers: false,
        ..FloodSettings::default()
    };
    assert!(magic_erase(&mut doc, id, (5, 5), 1.0, false, one));
    assert_eq!(px(&doc, 5, 5)[3], 0);
    assert_eq!(px(&doc, 29, 29)[3], 0);
    assert_eq!(px(&doc, 50, 15), RED, "the island is not connected");
    assert_eq!(px(&doc, 40, 5), BLUE);
    let every = FloodSettings {
        contiguous: false,
        ..one
    };
    assert!(magic_erase(&mut doc, id, (50, 15), 1.0, false, every));
    assert_eq!(px(&doc, 50, 15)[3], 0);
}

#[test]
fn the_magic_eraser_opacity_and_selection_hold_back_the_erasing() {
    let (mut doc, id) = two_colours();
    let flood = FloodSettings::default();
    assert!(magic_erase(&mut doc, id, (5, 5), 0.5, false, flood));
    let half = px(&doc, 5, 5)[3];
    assert!((120..=135).contains(&half), "half erased, got {half}");
    let (mut doc, id) = two_colours();
    doc.selection = Some(photogon_core::tile::Plane::new(0));
    assert!(
        !magic_erase(&mut doc, id, (5, 5), 1.0, false, flood),
        "an empty selection protects everything"
    );
    assert_eq!(px(&doc, 5, 5), RED);
}

#[test]
fn anti_aliasing_clears_a_mixed_edge_by_what_it_holds_of_the_region() {
    let flood = FloodSettings {
        tolerance: 10,
        ..FloodSettings::default()
    };
    // A sharp edge has nothing to share out: all of the red goes.
    let (mut doc, id) = two_colours();
    assert!(magic_erase(&mut doc, id, (5, 5), 1.0, true, flood));
    assert_eq!(px(&doc, 5, 5)[3], 0, "the middle is fully cleared");
    assert_eq!(px(&doc, 29, 15)[3], 0, "no rim of red is left");
    assert_eq!(px(&doc, 30, 15), BLUE, "nothing outside the region changes");
    // A column that is half red and half blue keeps its half of blue.
    let (mut doc, id) = two_colours();
    let half: [u8; 4] = std::array::from_fn(|c| RED[c] / 2 + BLUE[c] / 2 + (RED[c] & BLUE[c] & 1));
    let layer = doc.layer_mut(id).unwrap();
    (0..30).for_each(|y| layer.pixels.set8(29, y, half));
    assert!(magic_erase(&mut doc, id, (5, 5), 1.0, true, flood));
    let edge = px(&doc, 29, 15);
    assert!(edge[3].abs_diff(128) <= 3, "partly cleared: {edge:?}");
    assert!((0..3).all(|c| edge[c].abs_diff(BLUE[c]) <= 4), "{edge:?}");
}

/// Red with a one pixel wide blue wall at x = 20 and red again behind it.
fn walled() -> (Document, LayerId) {
    let (mut doc, id) = two_colours();
    let layer = doc.layer_mut(id).unwrap();
    for y in 0..30 {
        for x in 0..60 {
            layer.pixels.set8(x, y, if x == 20 { BLUE } else { RED });
        }
    }
    (doc, id)
}

fn erase(limits: Limits, kit: Similar) -> (Document, LayerId) {
    let (mut doc, id) = walled();
    let kit = StrokeKit {
        similar: Some(Similar {
            tolerance: 0.1,
            limits,
            ..kit
        }),
        ..StrokeKit::default()
    };
    let at = [(12.0, 15.0), (12.0, 15.0)];
    draw_with(&mut doc, id, brush(24.0), kit, StrokeMode::Erase, &at);
    (doc, id)
}

#[test]
fn a_contiguous_eraser_does_not_reach_behind_a_wall() {
    let (doc, _) = erase(Limits::Contiguous, Similar::default());
    assert_eq!(px(&doc, 12, 15)[3], 0);
    assert_eq!((px(&doc, 20, 15), px(&doc, 22, 15)), (BLUE, RED));
    let (doc, _) = erase(Limits::Discontiguous, Similar::default());
    assert_eq!(px(&doc, 22, 15)[3], 0, "alike, so it goes as well");
    assert_eq!(px(&doc, 20, 15), BLUE);
}

#[test]
fn the_swatch_and_the_protected_colour_are_minded() {
    let unit = |c: [u8; 4]| c.map(|v| f32::from(v) / 255.0);
    let blue = Similar {
        sampling: Sampling::Swatch,
        swatch: unit(BLUE),
        ..Similar::default()
    };
    let (doc, _) = erase(Limits::Discontiguous, blue);
    assert_eq!(px(&doc, 20, 15)[3], 0, "only the background color goes");
    assert_eq!(px(&doc, 12, 15), RED);
    let kept = Similar {
        protect: Some(unit(RED)),
        ..Similar::default()
    };
    let (doc, _) = erase(Limits::Discontiguous, kept);
    assert_eq!(px(&doc, 12, 15), RED, "the foreground color is protected");
}
