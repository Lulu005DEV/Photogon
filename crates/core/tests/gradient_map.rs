//! Gradient Map with several colours: pixels, saving, PSD, and 0.1.0 files.

#![allow(clippy::unwrap_used)]

use photogon_core::adjust::{self, Adjustment};
use photogon_core::fill::{ColorRamp, Stop};
use photogon_core::io::psd;
use photogon_core::{Document, Layer, LayerKind};

fn four_colours() -> ColorRamp {
    let at = Stop::new;
    ColorRamp::of(vec![
        at(0.0, [0, 0, 0, 255]),
        at(1.0 / 3.0, [200, 0, 0, 255]),
        at(2.0 / 3.0, [250, 200, 0, 255]),
        at(1.0, [255, 255, 255, 255]),
    ])
}

fn map(ramp: Option<ColorRamp>) -> Adjustment {
    Adjustment::GradientMap {
        dark: [0, 0, 0, 255],
        light: [255, 255, 255, 255],
        ramp,
    }
}

#[test]
fn a_map_with_four_colours_recolours_by_lightness() {
    let mut doc = Document::new(4, 1, Some([0, 0, 0, 255]));
    let id = doc.active.unwrap();
    let layer = doc.layer_mut(id).unwrap();
    for (x, v) in [0u8, 85, 170, 255].into_iter().enumerate() {
        layer.pixels.set8(x as i32, 0, [v, v, v, 255]);
    }
    assert!(adjust::apply_to_layer(
        &mut doc,
        id,
        &map(Some(four_colours()))
    ));
    let layer = doc.active_layer().unwrap();
    let near = |got: [u8; 4], want: [u8; 3]| (0..3).all(|i| got[i].abs_diff(want[i]) <= 2);
    assert!(near(layer.pixels.get8(0, 0), [0, 0, 0]));
    assert!(
        near(layer.pixels.get8(1, 0), [200, 0, 0]),
        "{:?}",
        layer.pixels.get8(1, 0)
    );
    assert!(
        near(layer.pixels.get8(2, 0), [250, 200, 0]),
        "{:?}",
        layer.pixels.get8(2, 0)
    );
    assert!(near(layer.pixels.get8(3, 0), [255, 255, 255]));
}

#[test]
fn without_a_ramp_the_two_colours_work_as_in_0_1_0() {
    let mut doc = Document::new(2, 2, Some([128, 128, 128, 255]));
    let id = doc.active.unwrap();
    let two = Adjustment::GradientMap {
        dark: [0, 0, 100, 255],
        light: [200, 100, 0, 255],
        ramp: None,
    };
    assert!(adjust::apply_to_layer(&mut doc, id, &two));
    let p = doc.active_layer().unwrap().pixels.get8(0, 0);
    assert!(
        p[0].abs_diff(100) <= 2 && p[1].abs_diff(50) <= 2 && p[2].abs_diff(50) <= 2,
        "{p:?}"
    );
}

#[test]
fn a_map_without_a_ramp_is_written_exactly_as_0_1_0_wrote_it() {
    let old = Adjustment::GradientMap {
        dark: [20, 0, 60, 255],
        light: [255, 200, 90, 255],
        ramp: None,
    };
    let text = serde_json::to_string(&old).unwrap();
    assert_eq!(
        text,
        r#"{"GradientMap":{"dark":[20,0,60,255],"light":[255,200,90,255]}}"#
    );
    let back: Adjustment = serde_json::from_str(&text).unwrap();
    assert_eq!(back, old);
    let new = map(Some(four_colours()));
    let again: Adjustment = serde_json::from_str(&serde_json::to_string(&new).unwrap()).unwrap();
    assert_eq!(again, new);
}

fn through_psd(settings: &Adjustment) -> (Adjustment, Vec<String>) {
    let mut doc = Document::new(16, 16, Some([120, 80, 200, 255]));
    let kind = LayerKind::Adjustment(Box::new(settings.clone()));
    let layer = Layer::new(doc.allocate_id(), "Map", kind);
    doc.insert_top(layer);
    let (bytes, out_warnings) = psd::to_bytes(&doc).unwrap();
    assert!(out_warnings.is_empty(), "{out_warnings:?}");
    let loaded = psd::from_bytes(&bytes).unwrap();
    let id = *loaded.doc.root().last().unwrap();
    let LayerKind::Adjustment(read) = &loaded.doc.layer(id).unwrap().props.kind else {
        panic!("the adjustment layer did not come back");
    };
    (
        read.as_ref().clone(),
        loaded.warnings.iter().map(ToString::to_string).collect(),
    )
}

#[test]
fn every_stop_of_a_map_survives_a_psd_round_trip() {
    let (read, warnings) = through_psd(&map(Some(four_colours())));
    assert!(warnings.is_empty(), "{warnings:?}");
    let Adjustment::GradientMap {
        ramp: Some(ramp),
        dark,
        light,
    } = read
    else {
        panic!("the ramp was lost: {read:?}");
    };
    assert_eq!(ramp.stops.len(), 4);
    assert_eq!(ramp.stops[1].color, [200, 0, 0, 255]);
    assert!((ramp.stops[2].pos - 2.0 / 3.0).abs() < 1e-3);
    assert_eq!((dark, light), ([0, 0, 0, 255], [255, 255, 255, 255]));
}

#[test]
fn two_colours_at_the_ends_stay_a_plain_two_colour_map() {
    let (read, _) = through_psd(&map(None));
    assert_eq!(read, map(None));
}

/// Writes a PSD for `scripts/verify-samples.py`, which reads it back with
/// `psd-tools`. Does nothing unless `PHOTOGON_SAMPLE_DIR` names a folder.
#[test]
fn write_a_four_colour_map_for_other_programs() {
    let Some(dir) = std::env::var_os("PHOTOGON_SAMPLE_DIR") else {
        return;
    };
    let mut doc = Document::new(16, 16, Some([120, 80, 200, 255]));
    let kind = LayerKind::Adjustment(Box::new(map(Some(four_colours()))));
    let layer = Layer::new(doc.allocate_id(), "Map", kind);
    doc.insert_top(layer);
    let (bytes, warnings) = psd::to_bytes(&doc).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let dir = std::path::Path::new(&dir);
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join("gradient-map.psd"), bytes).unwrap();
}
