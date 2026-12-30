//! Saving PDF and SVG.

#![allow(clippy::unwrap_used)]

mod common;

use common::export::{red_box, sample, shape_layer, written};
use photogon_core::io::layered::Samples;
use photogon_core::io::pdf::{self, Options as PdfOptions, Pages};
use photogon_core::io::svg;
use photogon_core::io::{ExportFormat, Options, Resize};
use photogon_core::{Document, IRect, Layer};

#[test]
fn pdf_is_a_page_with_the_picture() {
    let (bytes, _) = written(&sample(), ExportFormat::Pdf, Options::default());
    assert!(bytes.starts_with(b"%PDF-"));
    let sizes = pdf::page_sizes(&bytes).unwrap();
    assert_eq!(sizes, vec![(120.0 * 72.0 / 72.0, 90.0)]);
    let options = PdfOptions {
        dpi: 72.0,
        pages: Pages::All,
    };
    let pictures = pdf::render(&bytes, options).unwrap();
    let Samples::Eight(px) = &pictures[0].samples else {
        panic!("8-bit page expected");
    };
    let at = |x: usize, y: usize| &px[(y * 120 + x) * 4..][..4];
    assert!(at(50, 50)[0].abs_diff(200) < 4 && at(50, 50)[1].abs_diff(40) < 4);
    assert!(
        at(15, 15)[..3].iter().all(|&c| c > 250),
        "see-through shows the white page"
    );
}

#[test]
fn pdf_page_size_follows_the_resolution() {
    let mut doc = sample();
    doc.info.dpi = 144.0;
    let (bytes, _) = written(&doc, ExportFormat::Pdf, Options::default());
    assert_eq!(pdf::page_sizes(&bytes).unwrap(), vec![(60.0, 45.0)]);
}

#[test]
fn svg_of_shapes_alone_is_all_vectors() {
    let mut doc = Document::empty(100, 80);
    shape_layer(&mut doc, red_box());
    let (bytes, notes) = written(&doc, ExportFormat::Svg, Options::default());
    let text = String::from_utf8(bytes.clone()).unwrap();
    assert!(text.contains("<path") && !text.contains("<image"), "{text}");
    assert!(text.contains("fill=\"#ff0000\""));
    assert!(notes.is_empty(), "{notes:?}");
    let picture = svg::render(&bytes, None, svg::Options::default()).unwrap();
    assert_eq!(picture.get_pixel(10, 10).0, [255, 0, 0, 255]);
    assert_eq!(picture.get_pixel(60, 60).0[3], 0);
}

#[test]
fn svg_keeps_shapes_above_the_picture_as_vectors() {
    let mut doc = Document::new(100, 80, Some([10, 20, 200, 255]));
    shape_layer(&mut doc, red_box());
    let (bytes, notes) = written(&doc, ExportFormat::Svg, Options::default());
    let text = String::from_utf8(bytes.clone()).unwrap();
    assert!(text.contains("<image") && text.contains("<path"));
    assert!(
        notes.iter().any(|n| n.contains("drawn as one picture")),
        "{notes:?}"
    );
    let picture = svg::render(&bytes, None, svg::Options::default()).unwrap();
    assert_eq!(picture.get_pixel(10, 10).0, [255, 0, 0, 255]);
    assert_eq!(picture.get_pixel(60, 60).0, [10, 20, 200, 255]);
}

#[test]
fn svg_with_a_pixel_layer_on_top_is_one_picture() {
    let mut doc = Document::empty(100, 80);
    shape_layer(&mut doc, red_box());
    let mut top = Layer::raster(doc.allocate_id(), "Pixels");
    top.write_canvas8(IRect::new(0, 0, 100, 80), &vec![[0, 255, 0, 255]; 8000]);
    doc.insert_top(top);
    let text = String::from_utf8(written(&doc, ExportFormat::Svg, Options::default()).0).unwrap();
    assert!(text.contains("<image") && !text.contains("<path"));
}

#[test]
fn svg_shows_at_the_resized_size() {
    let mut doc = Document::empty(100, 80);
    shape_layer(&mut doc, red_box());
    let options = Options {
        resize: Resize::Percent(200),
        ..Options::default()
    };
    let (bytes, _) = written(&doc, ExportFormat::Svg, options);
    let picture = svg::render(&bytes, None, svg::Options::default()).unwrap();
    assert_eq!(picture.dimensions(), (200, 160));
    assert_eq!(
        picture.get_pixel(60, 40).0,
        [255, 0, 0, 255],
        "vectors scale up"
    );
}
