//! Opening AVIF files. The files are made by `ravif` inside the tests, so this
//! checks that what Photogon writes can be read back; it does not show that
//! files from cameras, phones or other encoders open (UNTESTED).

#![allow(clippy::unwrap_used)]

use photogon_core::depth::Depth;
use photogon_core::io;
use ravif::{BitDepth, Encoder, Img, RGBA8};

fn picture(w: usize, h: usize, alpha: impl Fn(usize, usize) -> u8) -> Vec<RGBA8> {
    let mut v = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            v.push(RGBA8::new(
                (x * 255 / (w - 1)) as u8,
                (y * 255 / (h - 1)) as u8,
                128,
                alpha(x, y),
            ));
        }
    }
    v
}

fn write(name: &str, bytes: &[u8]) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("photogon-avif-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

fn encode(pixels: &[RGBA8], w: usize, h: usize, depth: BitDepth) -> Vec<u8> {
    Encoder::new()
        .with_quality(95.0)
        .with_alpha_quality(100.0)
        .with_speed(10)
        .with_bit_depth(depth)
        .encode_rgba(Img::new(pixels, w, h))
        .unwrap()
        .avif_file
}

fn close(a: f32, b: f32, tolerance: f32) -> bool {
    (a - b).abs() <= tolerance
}

#[test]
fn an_opaque_picture_comes_back_close_to_what_was_written() {
    let pixels = picture(64, 48, |_, _| 255);
    let path = write("opaque.avif", &encode(&pixels, 64, 48, BitDepth::Eight));
    let loaded = io::open(&path).unwrap();
    let doc = loaded.doc;
    assert_eq!((doc.width, doc.height), (64, 48));
    assert_eq!(doc.depth, Depth::Eight);
    let layer = doc.layers().next().unwrap();
    for (x, y) in [(8usize, 8usize), (40, 20), (60, 44)] {
        let want = pixels[y * 64 + x];
        let got = layer.pixels.get(x as i32, y as i32);
        assert!(
            close(got[0], f32::from(want.r) / 255.0, 0.08),
            "({x},{y}) red {got:?}"
        );
        assert!(
            close(got[1], f32::from(want.g) / 255.0, 0.08),
            "({x},{y}) green {got:?}"
        );
        assert!(close(got[2], 128.0 / 255.0, 0.08), "({x},{y}) blue {got:?}");
        assert_eq!(got[3], 1.0);
    }
}

#[test]
fn transparency_is_kept() {
    let pixels = picture(48, 48, |x, _| if x < 24 { 0 } else { 255 });
    let path = write("alpha.avif", &encode(&pixels, 48, 48, BitDepth::Eight));
    let doc = io::open(&path).unwrap().doc;
    let layer = doc.layers().next().unwrap();
    assert!(layer.pixels.get(5, 24)[3] < 0.1);
    assert!(layer.pixels.get(40, 24)[3] > 0.9);
}

#[test]
fn a_ten_bit_file_opens_as_a_sixteen_bit_document() {
    let pixels = picture(32, 32, |_, _| 255);
    let path = write("ten.avif", &encode(&pixels, 32, 32, BitDepth::Ten));
    let doc = io::open(&path).unwrap().doc;
    assert_eq!(doc.depth, Depth::Sixteen);
    assert_eq!((doc.width, doc.height), (32, 32));
    // The 10-bit samples were scaled up, so the picture is not nearly black.
    let layer = doc.layers().next().unwrap();
    let got = layer.pixels.get(31, 16);
    assert!(
        close(got[0], 1.0, 0.08) && close(got[2], 128.0 / 255.0, 0.08),
        "{got:?}"
    );
}

#[test]
fn a_damaged_or_foreign_file_is_an_error_and_not_a_panic() {
    let good = encode(&picture(32, 32, |_, _| 255), 32, 32, BitDepth::Eight);
    let cut = write("cut.avif", &good[..good.len() / 2]);
    assert!(io::open(&cut).is_err());
    let junk = write("junk.avif", b"definitely not an image");
    assert!(io::open(&junk).is_err());
    let empty = write("empty.avif", b"");
    assert!(io::open(&empty).is_err());
}
