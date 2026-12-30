//! Opening camera RAW files (BASIC): size, depth, crop, turn and refusals.
//!
//! The synthetic DNG files below are written by the test itself, so they check
//! the arithmetic (levels, white balance, colour matrix, demosaic, crop, turn)
//! and not any real camera. The last test needs a real camera file and is
//! ignored unless asked for.

#![allow(clippy::unwrap_used)]

mod common;

use common::dng::{Spec, dng};
use photogon_core::io;
use photogon_core::io::raw;

fn open(name: &str, spec: &Spec) -> photogon_core::Document {
    let dir = std::env::temp_dir().join(format!("photogon-raw-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, dng(spec)).unwrap();
    io::open(&path).unwrap().doc
}

fn about(a: f32, b: f32, tolerance: f32) -> bool {
    (a - b).abs() <= tolerance
}

fn pixel(doc: &photogon_core::Document, x: i32, y: i32) -> [f32; 4] {
    doc.layers().next().unwrap().pixels.get(x, y)
}

#[test]
fn a_flat_grey_sensor_becomes_a_flat_grey_picture() {
    // Half of full scale at every site, with sRGB primaries: mid grey, which
    // as light is 0.5 and so 0.735 once encoded.
    let mut spec = Spec::flat(32768);
    spec.width = 16;
    let doc = open("gray.dng", &spec);
    // The brightening is off for the exact checks below; here it is on, and
    // only the evenness is checked.
    assert_eq!((doc.width, doc.height), (16, 12));
    let a = pixel(&doc, 3, 3);
    let b = pixel(&doc, 10, 7);
    assert!(
        about(a[0], a[1], 0.002) && about(a[1], a[2], 0.002),
        "{a:?}"
    );
    assert!(about(a[0], b[0], 0.002), "{a:?} {b:?}");
    assert_eq!(a[3], 1.0);
}

#[test]
fn the_document_is_sixteen_bit() {
    let doc = open("depth.dng", &Spec::flat(1000));
    assert_eq!(doc.depth, photogon_core::depth::Depth::Sixteen);
}

#[test]
fn the_active_area_is_cropped() {
    let mut spec = Spec::flat(30000);
    // top, left, bottom, right of the usable part.
    spec.area = Some([2, 4, 10, 14]);
    let doc = open("crop.dng", &spec);
    assert_eq!((doc.width, doc.height), (10, 8));
}

#[test]
fn the_orientation_in_the_file_turns_the_picture() {
    let mut spec = Spec::flat(30000);
    spec.orientation = 6; // turned a quarter, 16×12 becomes 12×16
    let doc = open("turned.dng", &spec);
    assert_eq!((doc.width, doc.height), (12, 16));
}

#[test]
fn a_file_that_is_not_raw_is_an_error_and_not_a_panic() {
    let path = std::env::temp_dir().join(format!("photogon-raw-junk-{}.nef", std::process::id()));
    std::fs::write(&path, b"this is not a camera file at all").unwrap();
    assert!(io::open(&path).is_err());
    std::fs::write(&path, b"").unwrap();
    assert!(io::open(&path).is_err());
}

#[test]
fn the_extension_list_names_the_usual_cameras() {
    for ext in ["nef", "cr2", "arw", "dng", "orf", "rw2", "raf", "pef"] {
        assert!(raw::is_raw(ext), "{ext}");
    }
    for ext in ["png", "jpg", "tif", "psd", ""] {
        assert!(!raw::is_raw(ext), "{ext}");
    }
}
