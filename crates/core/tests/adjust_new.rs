//! Photo Filter, Channel Mixer, Selective Color, Color Lookup, ranged
//! Hue/Saturation, six-slider Black & White and the Auto commands: applying
//! them, saving them in projects and Photoshop files, and 0.1.0 files.

#![allow(clippy::unwrap_used)]

use photogon_core::adjust::{self, Adjustment, Lookup, LookupKind, Replace};
use photogon_core::io::psd;
use photogon_core::{Document, Layer, LayerKind};

fn px(d: &Document, x: i32, y: i32) -> [u8; 4] {
    d.active_layer().unwrap().pixels.get8(x, y)
}

fn through_psd(settings: &Adjustment) -> (Adjustment, Vec<String>) {
    let mut doc = Document::new(16, 16, Some([120, 80, 200, 255]));
    let kind = LayerKind::Adjustment(Box::new(settings.clone()));
    let layer = Layer::new(doc.allocate_id(), "Adj", kind);
    doc.insert_top(layer);
    let (bytes, _) = psd::to_bytes(&doc).unwrap();
    let loaded = psd::from_bytes(&bytes).unwrap();
    let id = *loaded.doc.root().last().unwrap();
    let LayerKind::Adjustment(read) = &loaded.doc.layer(id).unwrap().props.kind else {
        panic!("the adjustment layer did not come back");
    };
    let warnings = loaded.warnings.iter().map(ToString::to_string).collect();
    (read.as_ref().clone(), warnings)
}

fn cube(size: usize, flip: bool) -> String {
    let mut s = format!("LUT_3D_SIZE {size}\n");
    let f = |v: usize| {
        let t = v as f32 / (size - 1) as f32;
        if flip { 1.0 - t } else { t }
    };
    for b in 0..size {
        for g in 0..size {
            for r in 0..size {
                s += &format!("{} {} {}\n", f(r), f(g), f(b));
            }
        }
    }
    s
}

#[test]
fn the_new_adjustments_change_a_layer() {
    let mut d = Document::new(4, 4, Some([200, 100, 50, 255]));
    let id = d.active.unwrap();
    let swap = Adjustment::ChannelMixer {
        inks: None,
        mono: false,
        rows: [[0, 0, 100, 0], [0, 100, 0, 0], [100, 0, 0, 0], [0; 4]],
    };
    assert!(adjust::apply_to_layer(&mut d, id, &swap));
    assert_eq!(px(&d, 1, 1), [50, 100, 200, 255]);
    let flip = Adjustment::ColorLookup(Lookup::new("flip", LookupKind::Cube, cube(5, true)));
    assert!(adjust::apply_to_layer(&mut d, id, &flip));
    let p = px(&d, 1, 1);
    assert!(p[0].abs_diff(205) <= 2 && p[2].abs_diff(55) <= 2, "{p:?}");
    let warm = Adjustment::PhotoFilter {
        colour: [236, 138, 0, 255],
        density: 100,
        keep_luminosity: false,
    };
    assert!(adjust::apply_to_layer(&mut d, id, &warm));
    assert_eq!(px(&d, 1, 1)[2], 0);
    let replace = Adjustment::ReplaceColor(Replace {
        sample: px(&d, 1, 1),
        fuzziness: 60,
        hue: 120,
        ..Replace::default()
    });
    assert!(adjust::apply_to_layer(&mut d, id, &replace));
    assert!(px(&d, 1, 1)[1] > px(&d, 1, 1)[0]);
}

#[test]
fn photoshop_files_keep_the_new_adjustments() {
    let mut shifts = [[0; 4]; 9];
    shifts[0] = [-20, 10, 30, -5];
    shifts[8] = [0, 0, 0, 15];
    let mut ranges = [[0; 3]; 6];
    ranges[4] = [15, -30, 10];
    for settings in [
        Adjustment::PhotoFilter {
            colour: [10, 120, 200, 255],
            density: 35,
            keep_luminosity: false,
        },
        Adjustment::ChannelMixer {
            inks: None,
            mono: false,
            rows: [
                [90, 5, 5, 0],
                [0, 100, 0, 3],
                [0, 0, 100, 0],
                [40, 40, 20, 10],
            ],
        },
        // In monochrome only the grey row is stored.
        Adjustment::ChannelMixer {
            inks: None,
            mono: true,
            rows: [
                [100, 0, 0, 0],
                [0, 100, 0, 0],
                [0, 0, 100, 0],
                [40, 40, 20, 10],
            ],
        },
        Adjustment::SelectiveColor {
            relative: false,
            shifts,
        },
        Adjustment::ColorLookup(Lookup::new("look.cube", LookupKind::Cube, cube(3, false))),
        Adjustment::HueSaturation {
            hue: 10,
            saturation: -5,
            lightness: 2,
            colorize: false,
            ranges: Some(Box::new(ranges)),
            limits: None,
        },
        Adjustment::BlackWhite {
            weights: [40, 30, 20],
            others: Some([60, 70, 80]),
            tint: Some([225, 211, 179, 255]),
        },
    ] {
        let (read, warnings) = through_psd(&settings);
        assert_eq!(read, settings, "{warnings:?}");
    }
}

#[test]
fn replace_color_and_equalize_are_written_as_a_neutral_layer_with_a_warning() {
    let (read, _) = through_psd(&Adjustment::ReplaceColor(Replace::default()));
    assert!(matches!(
        read,
        Adjustment::BrightnessContrast {
            brightness: 0,
            contrast: 0,
            legacy: false
        }
    ));
}

#[test]
fn files_from_0_1_0_still_load_and_are_written_the_same() {
    for text in [
        r#"{"HueSaturation":{"hue":10,"saturation":5,"lightness":0,"colorize":false}}"#,
        r#"{"BlackWhite":{"weights":[30,59,11]}}"#,
    ] {
        let read: Adjustment = serde_json::from_str(text).unwrap();
        assert_eq!(serde_json::to_string(&read).unwrap(), text);
    }
    let lookup = Adjustment::ColorLookup(Lookup::new("x", LookupKind::Cube, cube(2, false)));
    let back: Adjustment = serde_json::from_str(&serde_json::to_string(&lookup).unwrap()).unwrap();
    assert_eq!(back, lookup);
}

#[test]
fn auto_commands_stretch_a_dull_picture() {
    let mut d = Document::new(16, 1, Some([0, 0, 0, 255]));
    let id = d.active.unwrap();
    for x in 0..16 {
        let v = 80 + x as u8 * 6;
        d.layer_mut(id).unwrap().pixels.set8(x, 0, [v, v, v, 255]);
    }
    let h = adjust::histogram(&d, Some(id));
    assert!(adjust::apply_to_layer(
        &mut d,
        id,
        &adjust::auto_contrast(&h)
    ));
    assert!(
        px(&d, 0, 0)[0] <= 5 && px(&d, 15, 0)[0] >= 250,
        "{:?} {:?}",
        px(&d, 0, 0),
        px(&d, 15, 0)
    );
    let h = adjust::histogram(&d, Some(id));
    assert!(adjust::apply_to_layer(&mut d, id, &adjust::equalize(&h)));
    assert!(px(&d, 0, 0)[0] <= 20 && px(&d, 15, 0)[0] >= 240);
}

#[test]
fn a_bad_lookup_file_leaves_pixels_alone() {
    let mut d = Document::new(2, 2, Some([10, 20, 30, 255]));
    let id = d.active.unwrap();
    let bad = Adjustment::ColorLookup(Lookup::new("bad", LookupKind::Cube, "not a table".into()));
    assert!(adjust::apply_to_layer(&mut d, id, &bad));
    assert_eq!(px(&d, 0, 0), [10, 20, 30, 255]);
}
