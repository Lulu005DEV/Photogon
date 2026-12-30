//! The brush parts added in 0.3: Transfer opacity, flips, noise, wet edges,
//! pose, the pressure buttons and the square tip.

#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use photogon_core::color::{BLACK, WHITE};
use photogon_core::paint::{
    BrushImages, BrushSettings, Control, Mask, Pose, Stroke, StrokeKit, StrokeMode, Symmetry,
    TipKind,
};
use photogon_core::{Document, LayerId};

fn page() -> (Document, LayerId) {
    let doc = Document::new(640, 420, Some(WHITE));
    let id = doc.active.unwrap();
    (doc, id)
}

fn hard(size: f32) -> BrushSettings {
    BrushSettings {
        size,
        hardness: 1.0,
        ..BrushSettings::default()
    }
}

fn dark(doc: &Document, x: i32, y: i32) -> u8 {
    255 - doc.active_layer().unwrap().pixels.get8(x, y)[0]
}

/// One stroke along `points`, pressing with `pressure`.
fn draw(
    doc: &mut Document,
    id: LayerId,
    b: BrushSettings,
    images: BrushImages,
    pressure: f32,
    points: &[(f32, f32)],
) {
    let kit = StrokeKit {
        images,
        pressure,
        ..StrokeKit::default()
    };
    let mode = StrokeMode::Paint(BLACK);
    let mut s = Stroke::begin_with(doc, id, mode, b, kit, points[0]).unwrap();
    for p in &points[1..] {
        s.line_to_pressed(doc, *p, pressure);
    }
    s.finish(doc);
}

fn plain(b: BrushSettings, pressure: f32, points: &[(f32, f32)]) -> Document {
    let (mut doc, id) = page();
    draw(&mut doc, id, b, BrushImages::default(), pressure, points);
    doc
}

const LINE: [(f32, f32); 2] = [(100.0, 200.0), (540.0, 200.0)];

#[test]
fn transfer_opacity_is_a_ceiling_that_dabs_laid_over_each_other_keep() {
    let mut b = hard(40.0);
    b.dynamics.opacity = Control::Pressure;
    let doc = plain(b, 0.5, &LINE);
    let v = dark(&doc, 320, 200);
    assert!((126..=129).contains(&v), "half pressure, half cover: {v}");
    // The same pressure on flow builds up to a full stroke instead.
    let mut f = hard(40.0);
    f.dynamics.flow = Control::Pressure;
    assert!(dark(&plain(f, 0.5, &LINE), 320, 200) > 240);
    // The minimum holds with no pressure at all.
    b.dynamics.opacity_min = 0.25;
    let v = dark(&plain(b, 0.0, &LINE), 320, 200);
    assert!((62..=66).contains(&v), "the minimum: {v}");
}

#[test]
fn opacity_jitter_varies_along_the_stroke_and_the_buttons_force_pressure() {
    let mut b = hard(30.0);
    b.spacing = 1.2;
    b.dynamics.opacity_jitter = 1.0;
    let doc = plain(b, 1.0, &LINE);
    let seen: Vec<u8> = (0..11).map(|i| dark(&doc, 100 + i * 36, 200)).collect();
    let (low, high) = (seen.iter().min().unwrap(), seen.iter().max().unwrap());
    assert!(high - low > 80, "{seen:?}");
    let mut b = hard(40.0);
    (b.pressure_size, b.pressure_opacity) = (true, true);
    let doc = plain(b, 0.5, &LINE);
    assert!((126..=129).contains(&dark(&doc, 320, 200)));
    assert_eq!(dark(&doc, 320, 212), 0, "half the size");
    assert_eq!(
        dark(&plain(b, 1.0, &LINE), 320, 217),
        255,
        "a mouse paints in full"
    );
}

#[test]
fn wet_edges_are_darker_at_the_rim_than_in_the_middle() {
    let b = BrushSettings {
        size: 80.0,
        hardness: 0.3,
        wet_edges: true,
        ..BrushSettings::default()
    };
    let doc = plain(b, 1.0, &LINE);
    let middle = dark(&doc, 320, 200);
    let rim = (200..240).map(|y| dark(&doc, 320, y)).max().unwrap();
    assert!(
        (100..=150).contains(&middle),
        "a half-clear middle: {middle}"
    );
    assert!(rim > middle + 40, "rim {rim}, middle {middle}");
}

#[test]
fn noise_grains_only_the_soft_part_of_the_tip() {
    let b = BrushSettings {
        size: 120.0,
        hardness: 0.4,
        noise: true,
        ..BrushSettings::default()
    };
    let doc = plain(b, 1.0, &[(320.0, 200.0)]);
    assert!(
        (-10..10).all(|d| dark(&doc, 320 + d, 200) == 255),
        "solid core"
    );
    let row: Vec<i32> = (0..30)
        .map(|d| i32::from(dark(&doc, 340 + d, 200)))
        .collect();
    let jumps: i32 = row.windows(2).map(|w| (w[0] - w[1]).abs()).sum();
    assert!(jumps > 300, "grainy: {jumps}");
    assert_eq!(dark(&doc, 385, 200), 0, "nothing outside the tip");
}

/// A tip that is solid in its left half only.
fn half_tip() -> BrushImages {
    let data = (0..32 * 32)
        .map(|i| if i % 32 < 16 { 255 } else { 0 })
        .collect();
    BrushImages {
        tip: Some(Arc::new(Mask::new(32, 32, data).unwrap())),
        ..BrushImages::default()
    }
}

fn stamp(b: BrushSettings) -> (u8, u8) {
    let (mut doc, id) = page();
    draw(&mut doc, id, b, half_tip(), 1.0, &[(300.0, 200.0)]);
    (dark(&doc, 285, 200), dark(&doc, 315, 200))
}

#[test]
fn flips_mirror_the_tip_and_flip_jitter_does_so_at_random() {
    let mut b = BrushSettings {
        tip: TipKind::Sampled,
        ..hard(64.0)
    };
    assert_eq!(stamp(b), (255, 0));
    b.flip_x = true;
    assert_eq!(stamp(b), (0, 255));
    b.flip_x = false;
    b.dynamics.flip_x = true;
    let mut left = 0;
    for seed in 1..60 {
        b.seed = seed;
        left += usize::from(stamp(b) == (255, 0));
    }
    assert!((12..48).contains(&left), "about half: {left}");
}

#[test]
fn a_mirrored_copy_of_a_picture_tip_is_a_mirror_image() {
    let b = BrushSettings {
        tip: TipKind::Sampled,
        symmetry: Symmetry::Vertical,
        ..hard(64.0)
    };
    let (mut doc, id) = page();
    draw(&mut doc, id, b, half_tip(), 1.0, &[(200.0, 200.0)]);
    // The mirror line is at 320, so the copy sits at 440 and faces the other way.
    assert_eq!((dark(&doc, 185, 200), dark(&doc, 215, 200)), (255, 0));
    assert_eq!((dark(&doc, 425, 200), dark(&doc, 455, 200)), (0, 255));
}

#[test]
fn the_pose_flattens_and_turns_the_tip() {
    let mut b = hard(80.0);
    b.pose = Pose {
        enabled: true,
        tilt_x: 1.0,
        ..Pose::default()
    };
    let doc = plain(b, 1.0, &[(320.0, 200.0)]);
    assert_eq!((dark(&doc, 355, 200), dark(&doc, 320, 220)), (255, 0));
    b.pose.rotation = 90.0;
    let doc = plain(b, 1.0, &[(320.0, 200.0)]);
    assert_eq!((dark(&doc, 355, 200), dark(&doc, 320, 235)), (0, 255));
}

#[test]
fn the_block_is_a_hard_square() {
    let doc = plain(BrushSettings::block(16.0), 1.0, &[(320.0, 200.0)]);
    let count = (0..420 * 640)
        .filter(|i| dark(&doc, i % 640, i / 640) == 255)
        .count();
    assert_eq!(count, 256);
    assert_eq!((dark(&doc, 313, 193), dark(&doc, 327, 207)), (255, 255));
}

#[test]
fn old_brushes_load_with_the_new_parts_switched_off() {
    let old = r#"{"size":30.0,"dynamics":{"size":"Pressure","flow_jitter":0.4}}"#;
    let b: BrushSettings = serde_json::from_str(old).unwrap();
    assert!(!b.noise && !b.wet_edges && !b.pose.enabled && !b.pressure_size);
    assert_eq!(b.dynamics.opacity, Control::Off);
    assert!(b.dynamics.shape_active() && b.dynamics.transfer_active());
    let mut d = b.dynamics;
    d.clear_shape();
    assert!(!d.shape_active() && d.transfer_active());
    d.clear_transfer();
    assert!(!d.is_active());
}
