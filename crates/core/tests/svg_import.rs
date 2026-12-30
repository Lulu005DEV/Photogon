//! Opening SVG files.

#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};

use photogon_core::io::svg::{self, Options};
use photogon_core::io::{self, IoError};
use resvg::usvg::{FontdbResolver, fontdb};

const RED_BOX: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50"
  viewBox="0 0 100 50"><rect x="0" y="0" width="50" height="50" fill="#ff0000"/></svg>"##;

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("photogon-svg-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

fn open(name: &str, text: &str) -> photogon_core::Document {
    let path = temp(name);
    std::fs::write(&path, text).unwrap();
    io::open(&path).unwrap().doc
}

fn pixel(doc: &photogon_core::Document, x: i32, y: i32) -> [f32; 4] {
    doc.layers().next().unwrap().pixels.get(x, y)
}

#[test]
fn an_svg_opens_at_the_size_it_asks_for() {
    let doc = open("box.svg", RED_BOX);
    assert_eq!((doc.width, doc.height), (100, 50));
    assert_eq!(doc.layer_count(), 1);
    assert_eq!(pixel(&doc, 10, 10), [1.0, 0.0, 0.0, 1.0]);
    // Outside the box nothing was drawn.
    assert_eq!(pixel(&doc, 80, 10)[3], 0.0);
}

#[test]
fn a_width_scales_the_picture_and_the_height_follows() {
    let path = temp("scaled.svg");
    std::fs::write(&path, RED_BOX).unwrap();
    let loaded = svg::load(&path, Options { width: Some(400) }).unwrap();
    assert_eq!((loaded.doc.width, loaded.doc.height), (400, 200));
    assert_eq!(pixel(&loaded.doc, 150, 100), [1.0, 0.0, 0.0, 1.0]);
    assert_eq!(pixel(&loaded.doc, 250, 100)[3], 0.0);
}

#[test]
fn natural_size_is_reported_without_drawing() {
    assert_eq!(
        svg::natural_size(RED_BOX.as_bytes()).unwrap(),
        (100.0, 50.0)
    );
}

#[test]
fn gzip_compressed_svg_opens() {
    let path = temp("blue.svgz");
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/blue.svgz"),
        &path,
    )
    .unwrap();
    let doc = io::open(&path).unwrap().doc;
    assert_eq!((doc.width, doc.height), (40, 30));
    assert_eq!(pixel(&doc, 5, 5), [0.0, 0.0, 1.0, 1.0]);
}

#[test]
fn a_broken_svg_is_an_error_and_not_a_panic() {
    let path = temp("broken.svg");
    std::fs::write(&path, "<svg><rect").unwrap();
    assert!(matches!(io::open(&path), Err(IoError::Unsupported(_))));
    std::fs::write(&path, "not xml at all").unwrap();
    assert!(io::open(&path).is_err());
}

#[test]
fn an_enormous_request_is_refused() {
    let path = temp("huge.svg");
    std::fs::write(&path, RED_BOX).unwrap();
    let err = svg::load(
        &path,
        Options {
            width: Some(29_000),
        },
    )
    .unwrap_err();
    assert!(err.to_string().contains("megapixels"), "{err}");
}

#[test]
fn a_linked_picture_is_found_beside_the_file() {
    let png = temp("linked.png");
    image::RgbaImage::from_pixel(8, 8, image::Rgba([0, 255, 0, 255]))
        .save(&png)
        .unwrap();
    let doc = open(
        "linking.svg",
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink"
           width="8" height="8"><image width="8" height="8" xlink:href="linked.png"/></svg>"#,
    );
    assert_eq!(pixel(&doc, 4, 4), [0.0, 1.0, 0.0, 1.0]);
}

#[test]
fn text_is_drawn_with_the_fonts_given() {
    let fonts_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fonts");
    let bytes = std::fs::read(fonts_dir.join("Outfit-Bold.ttf")).unwrap();
    let fonts = FontdbResolver::new(move || {
        let mut db = fontdb::Database::new();
        db.load_font_data(bytes.clone());
        db
    });
    let text = r##"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="60">
        <text x="5" y="45" font-family="Outfit" font-weight="bold" font-size="48"
              fill="#000000">HI</text></svg>"##;
    let image = svg::render_with_fonts(text.as_bytes(), None, Options::default(), &fonts).unwrap();
    let inked = image.pixels().filter(|p| p.0[3] > 200).count();
    assert!(
        inked > 200,
        "only {inked} opaque pixels; the text was not drawn"
    );
    // With no fonts there is nothing to draw it with.
    let none = FontdbResolver::new(fontdb::Database::new);
    let image = svg::render_with_fonts(text.as_bytes(), None, Options::default(), &none).unwrap();
    assert_eq!(image.pixels().filter(|p| p.0[3] > 0).count(), 0);
}
