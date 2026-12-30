//! A GIF or animated WebP opens with a layer for each frame, and a TIFF with a
//! layer for each page.

#![allow(clippy::unwrap_used)]

use std::io::Cursor;
use std::path::PathBuf;

use image::codecs::gif::{GifEncoder, Repeat};
use image::{Delay, Frame, RgbaImage};
use photogon_core::depth::Depth;
use photogon_core::io;
use tiff::encoder::{TiffEncoder, colortype};

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("photogon-layers-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

fn solid(w: u32, h: u32, rgba: [u8; 4]) -> RgbaImage {
    RgbaImage::from_pixel(w, h, image::Rgba(rgba))
}

fn gif(name: &str, frames: &[RgbaImage]) -> PathBuf {
    let path = temp(name);
    let mut encoder = GifEncoder::new(std::fs::File::create(&path).unwrap());
    encoder.set_repeat(Repeat::Infinite).unwrap();
    for (i, f) in frames.iter().enumerate() {
        let delay = Delay::from_numer_denom_ms(50 * (i as u32 + 1), 1);
        encoder
            .encode_frame(Frame::from_parts(f.clone(), 0, 0, delay))
            .unwrap();
    }
    path
}

fn visible(doc: &photogon_core::Document) -> Vec<bool> {
    doc.layers().map(|l| l.props.visible).collect()
}

fn names(doc: &photogon_core::Document) -> Vec<String> {
    doc.layers().map(|l| l.props.name.clone()).collect()
}

#[test]
fn every_frame_of_a_gif_is_a_layer() {
    let path = gif(
        "three.gif",
        &[
            solid(20, 10, [255, 0, 0, 255]),
            solid(20, 10, [0, 255, 0, 255]),
            solid(20, 10, [0, 0, 255, 255]),
        ],
    );
    let loaded = io::open(&path).unwrap();
    assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
    let doc = loaded.doc;
    assert_eq!((doc.width, doc.height), (20, 10));
    assert_eq!(names(&doc), ["Frame 1", "Frame 2", "Frame 3"]);
    assert_eq!(visible(&doc), [true, false, false]);
    let colours: Vec<[f32; 4]> = doc.layers().map(|l| l.pixels.get(5, 5)).collect();
    assert_eq!(colours[0], [1.0, 0.0, 0.0, 1.0]);
    assert_eq!(colours[1], [0.0, 1.0, 0.0, 1.0]);
    assert_eq!(colours[2], [0.0, 0.0, 1.0, 1.0]);
}

#[test]
fn a_gif_with_one_frame_is_an_ordinary_one_layer_picture() {
    let path = gif("one.gif", &[solid(8, 8, [10, 200, 30, 255])]);
    let doc = io::open(&path).unwrap().doc;
    // Opaque and flat, it is the Background, as in Photoshop.
    assert_eq!(names(&doc), ["Background"]);
    assert!(doc.background().is_some());
}

#[test]
fn an_animated_webp_opens_with_a_layer_for_each_frame() {
    let a = solid(16, 16, [255, 0, 0, 255]);
    let b = solid(16, 16, [0, 0, 255, 255]);
    let config = webp::WebPConfig::new().unwrap();
    let mut encoder = webp::AnimEncoder::new(16, 16, &config);
    encoder.add_frame(webp::AnimFrame::from_rgba(a.as_raw(), 16, 16, 0));
    encoder.add_frame(webp::AnimFrame::from_rgba(b.as_raw(), 16, 16, 100));
    let path = temp("anim.webp");
    std::fs::write(&path, &*encoder.encode()).unwrap();
    let doc = io::open(&path).unwrap().doc;
    assert_eq!(doc.layer_count(), 2);
    assert_eq!(visible(&doc), [true, false]);
}

#[test]
fn a_still_webp_stays_one_layer() {
    let a = solid(16, 16, [255, 0, 0, 255]);
    let bytes = webp::Encoder::from_rgba(a.as_raw(), 16, 16).encode_lossless();
    let path = temp("still.webp");
    std::fs::write(&path, &*bytes).unwrap();
    assert_eq!(io::open(&path).unwrap().doc.layer_count(), 1);
}

fn tiff_with_pages() -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    let mut enc = TiffEncoder::new(&mut out).unwrap();
    let red: Vec<u8> = [255, 0, 0].repeat(12 * 8);
    enc.write_image::<colortype::RGB8>(12, 8, &red).unwrap();
    let grey: Vec<u8> = vec![100; 20 * 6];
    enc.write_image::<colortype::Gray8>(20, 6, &grey).unwrap();
    let wide: Vec<u16> = [0, 65535, 0, 65535].repeat(4 * 4);
    enc.write_image::<colortype::RGBA16>(4, 4, &wide).unwrap();
    out.into_inner()
}

#[test]
fn every_page_of_a_tiff_is_a_layer_and_the_canvas_holds_the_largest() {
    let path = temp("pages.tif");
    std::fs::write(&path, tiff_with_pages()).unwrap();
    let loaded = io::open(&path).unwrap();
    assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
    let doc = loaded.doc;
    assert_eq!((doc.width, doc.height), (20, 8));
    assert_eq!(names(&doc), ["Page 1", "Page 2", "Page 3"]);
    assert_eq!(visible(&doc), [true, false, false]);
    let layers: Vec<_> = doc.layers().collect();
    assert_eq!(layers[0].pixels.get(3, 3), [1.0, 0.0, 0.0, 1.0]);
    let g = layers[1].pixels.get(3, 3);
    assert!(
        (g[0] - 100.0 / 255.0).abs() < 0.005 && g[0] == g[1] && g[3] == 1.0,
        "{g:?}"
    );
    assert_eq!(layers[2].pixels.get(1, 1), [0.0, 1.0, 0.0, 1.0]);
    assert_eq!(doc.active, Some(layers[0].id));
}

#[test]
fn a_tiff_page_of_a_kind_that_cannot_be_read_is_left_out_with_a_note() {
    let mut out = Cursor::new(Vec::new());
    let mut enc = TiffEncoder::new(&mut out).unwrap();
    enc.write_image::<colortype::RGB8>(4, 4, &[9; 48]).unwrap();
    enc.write_image::<colortype::CMYK8>(4, 4, &[9; 64]).unwrap();
    enc.write_image::<colortype::RGB8>(4, 4, &[9; 48]).unwrap();
    let path = temp("cmyk-page.tif");
    std::fs::write(&path, out.into_inner()).unwrap();
    let loaded = io::open(&path).unwrap();
    assert_eq!(loaded.doc.layer_count(), 2);
    assert!(
        loaded
            .warnings
            .iter()
            .any(|w| w.contains("Page 2") && w.contains("left out")),
        "{:?}",
        loaded.warnings
    );
}

#[test]
fn a_one_page_tiff_is_unchanged() {
    let mut out = Cursor::new(Vec::new());
    TiffEncoder::new(&mut out)
        .unwrap()
        .write_image::<colortype::RGB8>(4, 4, &[7; 48])
        .unwrap();
    let path = temp("single.tif");
    std::fs::write(&path, out.into_inner()).unwrap();
    let loaded = io::open(&path).unwrap();
    assert_eq!(names(&loaded.doc), ["Background"]);
    assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
    assert_eq!(loaded.doc.depth, Depth::Eight);
}
