//! A Photoshop file with one of each new adjustment layer, for
//! `scripts/verify-samples.py` to read with `psd-tools`.

#![allow(clippy::unwrap_used)]

use photogon_core::adjust::{Adjustment, Lookup, LookupKind};
use photogon_core::io::psd;
use photogon_core::{Document, Layer, LayerKind};

fn identity_cube() -> String {
    let mut s = String::from("LUT_3D_SIZE 3\n");
    for b in 0..3 {
        for g in 0..3 {
            for r in 0..3 {
                s += &format!("{} {} {}\n", r as f32 / 2.0, g as f32 / 2.0, b as f32 / 2.0);
            }
        }
    }
    s
}

fn layers() -> Vec<(&'static str, Adjustment)> {
    let mut shifts = [[0; 4]; 9];
    shifts[0] = [-20, 10, 30, -5];
    let mut ranges = [[0; 3]; 6];
    ranges[4] = [15, -30, 10];
    vec![
        (
            "Photo",
            Adjustment::PhotoFilter {
                colour: [10, 120, 200, 255],
                density: 35,
                keep_luminosity: false,
            },
        ),
        (
            "Mixer",
            Adjustment::ChannelMixer {
                inks: None,
                mono: false,
                rows: [[90, 5, 5, 0], [0, 100, 0, 3], [0, 0, 100, 0], [0; 4]],
            },
        ),
        (
            "Selective",
            Adjustment::SelectiveColor {
                relative: false,
                shifts,
            },
        ),
        (
            "Lookup",
            Adjustment::ColorLookup(Lookup::new("id.cube", LookupKind::Cube, identity_cube())),
        ),
        (
            "HueSat",
            Adjustment::HueSaturation {
                hue: 10,
                saturation: -5,
                lightness: 2,
                colorize: false,
                ranges: Some(Box::new(ranges)),
                limits: None,
            },
        ),
        (
            "BW",
            Adjustment::BlackWhite {
                weights: [40, 30, 20],
                others: Some([60, 70, 80]),
                tint: Some([225, 211, 179, 255]),
            },
        ),
    ]
}

/// Does nothing unless `PHOTOGON_SAMPLE_DIR` names a folder.
#[test]
fn write_the_new_adjustment_layers_for_other_programs() {
    let Some(dir) = std::env::var_os("PHOTOGON_SAMPLE_DIR") else {
        return;
    };
    let mut doc = Document::new(16, 16, Some([120, 80, 200, 255]));
    for (name, settings) in layers() {
        let kind = LayerKind::Adjustment(Box::new(settings));
        let layer = Layer::new(doc.allocate_id(), name, kind);
        doc.insert_top(layer);
    }
    let (bytes, warnings) = psd::to_bytes(&doc).unwrap();
    // The six Black & White sliders use Photogon's own hue weighting, and the
    // file says so.
    let known = |w: &String| w.contains("Black & White mixes are approximated");
    assert!(warnings.iter().all(known), "{warnings:?}");
    let dir = std::path::Path::new(&dir);
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join("new-adjustments.psd"), bytes).unwrap();
}
