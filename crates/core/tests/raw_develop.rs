//! Developing camera RAW data (BASIC): levels, white balance, demosaic and
//! brightening, checked against numbers worked out by hand. The files are
//! synthetic; see `common/dng.rs`. The last test needs a real camera file and is
//! ignored unless asked for.

#![allow(clippy::unwrap_used)]

mod common;

use std::path::PathBuf;

use common::dng::{Spec, dng};
use photogon_core::io::raw::{self, Settings};
use photogon_core::io::{self, ExportFormat};

fn srgb(linear: f32) -> f32 {
    photogon_core::transfer::linear_to_srgb(linear)
}

fn about(a: f32, b: f32, tolerance: f32) -> bool {
    (a - b).abs() <= tolerance
}

/// Opens without automatic brightening, as 16-bit RGB pixels in 0..1.
fn develop_exact(path: &std::path::Path) -> (usize, Vec<f32>) {
    let loaded = raw::load(
        path,
        Settings {
            auto_brighten: false,
        },
    )
    .unwrap();
    let doc = loaded.doc;
    let layer = doc.layers().next().unwrap();
    let (w, h) = (doc.width as usize, doc.height as usize);
    let mut v = Vec::with_capacity(w * h * 3);
    for y in 0..h {
        for x in 0..w {
            v.extend_from_slice(&layer.pixels.get(x as i32, y as i32)[..3]);
        }
    }
    (w, v)
}

fn developed_pixel(d: &(usize, Vec<f32>), x: usize, y: usize) -> [f32; 3] {
    let at = (y * d.0 + x) * 3;
    [d.1[at], d.1[at + 1], d.1[at + 2]]
}

fn pixel(doc: &photogon_core::Document, x: i32, y: i32) -> [f32; 4] {
    doc.layers().next().unwrap().pixels.get(x, y)
}

#[test]
fn levels_and_demosaic_follow_the_numbers() {
    // Red sites 40000, green 20000, blue 10000 on a black level of 0: with an
    // sRGB-primaries camera and no white balance the picture is a flat colour.
    let mut spec = Spec::flat(0);
    spec.value = Box::new(|_, _, c| [40000, 20000, 10000][usize::from(c)]);
    let path = std::env::temp_dir().join(format!("photogon-raw-exact-{}.dng", std::process::id()));
    std::fs::write(&path, dng(&spec)).unwrap();
    let developed = develop_exact(&path);
    let want = [40000.0, 20000.0, 10000.0].map(|v| srgb(v / 65535.0));
    for (x, y) in [(4, 4), (5, 4), (4, 5), (5, 5), (9, 7)] {
        let p = developed_pixel(&developed, x, y);
        for c in 0..3 {
            assert!(
                about(p[c], want[c], 0.002),
                "({x},{y}) channel {c}: {p:?} want {want:?}"
            );
        }
    }
}

#[test]
fn black_level_is_taken_away() {
    let mut spec = Spec::flat(0);
    spec.black = 1000;
    spec.white = 21000;
    // 11000 above black on a range of 20000 is 0.55 of the way.
    spec.value = Box::new(|_, _, _| 12000);
    let path = std::env::temp_dir().join(format!("photogon-raw-black-{}.dng", std::process::id()));
    std::fs::write(&path, dng(&spec)).unwrap();
    let developed = develop_exact(&path);
    let p = developed_pixel(&developed, 6, 6);
    assert!(about(p[1], srgb(0.55), 0.002), "{p:?}");
}

#[test]
fn white_balance_scales_red_and_blue() {
    // The camera sees white as (0.5, 1, 0.25): red must be doubled and blue
    // quadrupled. A neutral grey of those values must come out grey.
    let mut spec = Spec::flat(0);
    spec.neutral = Some([(1, 2), (1, 1), (1, 4)]);
    spec.value = Box::new(|_, _, c| [16384, 32768, 8192][usize::from(c)]);
    let path = std::env::temp_dir().join(format!("photogon-raw-wb-{}.dng", std::process::id()));
    std::fs::write(&path, dng(&spec)).unwrap();
    let developed = develop_exact(&path);
    let p = developed_pixel(&developed, 6, 6);
    assert!(
        about(p[0], p[1], 0.003) && about(p[1], p[2], 0.003),
        "not gray: {p:?}"
    );
    assert!(about(p[1], srgb(0.5), 0.003), "{p:?}");
}

#[test]
fn a_file_without_white_balance_gets_one_for_daylight() {
    // A camera that is not sRGB-like, with no neutral recorded. Daylight white
    // as the camera sees it is the sum of each row of camera-from-sRGB.
    let xyz_to_cam = [
        0.8198, -0.2239, -0.0724, -0.4871, 1.2008, 0.3196, -0.1181, 0.2012, 0.7937,
    ];
    let srgb_to_xyz = [
        [0.412_453, 0.357_580, 0.180_423],
        [0.212_671, 0.715_160, 0.072_169],
        [0.019_334, 0.119_193, 0.950_227],
    ];
    let white: Vec<f64> = (0..3)
        .map(|i| {
            (0..3)
                .map(|j| {
                    (0..3)
                        .map(|k| xyz_to_cam[i * 3 + k] * srgb_to_xyz[k][j])
                        .sum::<f64>()
                })
                .sum()
        })
        .collect();
    let mut spec = Spec::flat(0);
    spec.neutral = None;
    spec.matrix = xyz_to_cam;
    spec.value = Box::new(move |_, _, c| (white[usize::from(c)] * 30000.0) as u16);
    let path = std::env::temp_dir().join(format!("photogon-raw-day-{}.dng", std::process::id()));
    std::fs::write(&path, dng(&spec)).unwrap();
    let loaded = raw::load(
        &path,
        Settings {
            auto_brighten: false,
        },
    )
    .unwrap();
    assert!(
        loaded.warnings.iter().any(|w| w.contains("daylight")),
        "{:?}",
        loaded.warnings
    );
    let p = loaded.doc.layers().next().unwrap().pixels.get(6, 6);
    assert!(
        about(p[0], p[1], 0.01) && about(p[1], p[2], 0.01),
        "not neutral: {p:?}"
    );
}

#[test]
fn automatic_brightening_raises_a_dark_picture_and_leaves_a_bright_one() {
    let dark = Spec::flat(4000);
    let path = std::env::temp_dir().join(format!("photogon-raw-dark-{}.dng", std::process::id()));
    std::fs::write(&path, dng(&dark)).unwrap();
    let plain = develop_exact(&path);
    let bright = io::open(&path).unwrap().doc;
    let before = developed_pixel(&plain, 6, 6)[1];
    let after = pixel(&bright, 6, 6)[1];
    assert!(after > before + 0.1, "{before} {after}");
    let full = Spec::flat(65000);
    std::fs::write(&path, dng(&full)).unwrap();
    let a = developed_pixel(&develop_exact(&path), 6, 6)[1];
    let b = pixel(&io::open(&path).unwrap().doc, 6, 6)[1];
    assert!(about(a, b, 0.01), "{a} {b}");
}

/// With a real camera file: `PHOTOGON_RAW_SAMPLE=/path/to/file.NEF cargo test
/// -p photogon-core --test raw_import -- --ignored`. Set `PHOTOGON_RAW_OUT` to
/// also write the developed picture as a PNG to look at.
#[test]
#[ignore = "needs a real camera file; set PHOTOGON_RAW_SAMPLE"]
fn a_real_camera_file_opens() {
    let path = PathBuf::from(std::env::var("PHOTOGON_RAW_SAMPLE").unwrap());
    let started = std::time::Instant::now();
    let loaded = io::open(&path).unwrap();
    println!(
        "opened in {:?}: {}x{}",
        started.elapsed(),
        loaded.doc.width,
        loaded.doc.height
    );
    assert!(loaded.doc.width > 1000 && loaded.doc.height > 1000);
    if let Ok(out) = std::env::var("PHOTOGON_RAW_OUT") {
        io::export(&loaded.doc, std::path::Path::new(&out), ExportFormat::Png).unwrap();
    }
}
