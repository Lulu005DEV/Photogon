//! Saving flat files with their options, layered TIFF, and what a format
//! cannot hold.

#![allow(clippy::unwrap_used)]

use photogon_core::composite::flatten;
use photogon_core::io::{
    self, ExportFormat, JpegStyle, MetaKeep, Options, PngLevel, SaveKind, SaveTarget, TiffPacking,
    save_target, would_lose,
};
use photogon_core::{Depth, Document, IRect, Layer, Rgba8};

fn temp(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("photogon-save-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

/// 640 × 480, soft colors with some detail.
fn picture() -> Document {
    let mut doc = Document::new(640, 480, Some([255; 4]));
    let px: Vec<Rgba8> = (0..640 * 480)
        .map(|i| {
            let (x, y) = (i % 640, i / 640);
            let grain = ((x * 13 + y * 7) % 23) as u8;
            [(x / 3) as u8, (y / 2) as u8 / 2 + grain, 120, 255]
        })
        .collect();
    let canvas = doc.canvas();
    doc.active_layer_mut().unwrap().write_canvas8(canvas, &px);
    doc
}

fn apart(a: &Document, b: &Document) -> f64 {
    let (a, b) = (flatten(a), flatten(b));
    let sum: u64 = a
        .iter()
        .flatten()
        .zip(b.iter().flatten())
        .map(|(x, y)| u64::from(x.abs_diff(*y)))
        .sum();
    sum as f64 / (a.len() * 4) as f64
}

#[test]
fn every_jpeg_style_reads_back_and_quality_changes_the_size() {
    let doc = picture();
    let mut sizes = Vec::new();
    for style in [
        JpegStyle::Standard,
        JpegStyle::Optimized,
        JpegStyle::Progressive,
    ] {
        let mut target = SaveTarget::new(SaveKind::Jpeg);
        target.options.jpeg = style;
        target.quality = 10;
        let path = temp("style.jpg");
        let notes = save_target(&doc, &path, &target).unwrap();
        assert!(notes.iter().all(|n| !n.contains("fail")), "{notes:?}");
        let bytes = std::fs::read(&path).unwrap();
        let progressive = bytes.windows(2).any(|w| w == [0xFF, 0xC2]);
        assert_eq!(progressive, style == JpegStyle::Progressive);
        assert!(apart(&doc, &io::open(&path).unwrap().doc) < 3.0);
        sizes.push(bytes.len());
    }
    assert!(sizes[1] < sizes[0], "{sizes:?}");
    // Below this quality colors have half the detail, which some decoders get
    // wrong when each color comes in a scan of its own.
    for jpeg in [JpegStyle::Optimized, JpegStyle::Progressive] {
        let options = Options {
            jpeg,
            ..Options::default()
        };
        let back = io::rendered(&doc, ExportFormat::Jpeg(60), options).unwrap();
        let off: u64 = back
            .pixels
            .iter()
            .zip(flatten(&doc))
            .map(|(a, b)| u64::from(a[1].abs_diff(b[1])))
            .sum();
        assert!(off / (640 * 480) < 8, "{jpeg:?} {}", off / (640 * 480));
    }
    let size = |q| {
        let mut t = SaveTarget::new(SaveKind::Jpeg);
        t.quality = q;
        let format = t.format().unwrap();
        io::encoded_size(&doc, format, t.options).unwrap()
    };
    assert!(size(2) < size(6) && size(6) < size(12));
}

#[test]
fn a_layered_tiff_comes_back_with_its_layers() {
    let mut doc = picture();
    let mut layer = Layer::raster(doc.allocate_id(), "On top");
    layer.write_canvas8(IRect::new(10, 10, 50, 50), &[[255, 0, 0, 128]; 2500]);
    doc.insert_top(layer);
    let path = temp("layers.tif");
    for packing in [TiffPacking::None, TiffPacking::Lzw, TiffPacking::Zip] {
        let mut target = SaveTarget::new(SaveKind::Tiff);
        target.options.tiff = packing;
        target.options.tiff_layers = true;
        save_target(&doc, &path, &target).unwrap();
        let back = io::open(&path).unwrap().doc;
        assert_eq!(back.layers().count(), 2, "{packing:?}");
        assert!(back.layers().any(|l| l.props.name == "On top"));
        assert_eq!(apart(&doc, &back), 0.0);
        // Without the layers it is the same picture, flat.
        target.options.tiff_layers = false;
        save_target(&doc, &path, &target).unwrap();
        let flat = io::open(&path).unwrap().doc;
        assert_eq!(flat.layers().count(), 1);
        assert_eq!(apart(&doc, &flat), 0.0);
    }
}

#[test]
fn packed_files_are_smaller() {
    let doc = picture();
    let size = |format, options| io::encoded_size(&doc, format, options).unwrap();
    let tiff = |tiff| {
        let options = Options {
            tiff,
            ..Options::default()
        };
        size(ExportFormat::Tiff, options)
    };
    assert!(tiff(TiffPacking::Zip) < tiff(TiffPacking::None));
    assert!(tiff(TiffPacking::Lzw) < tiff(TiffPacking::None));
    // Noise, where three bytes for each pixel cost the most.
    let mut noisy = picture();
    let px: Vec<Rgba8> = (0..640u32 * 480)
        .map(|i| {
            let mut v = (i + 1).wrapping_mul(2_654_435_761);
            v = (v ^ (v >> 15)).wrapping_mul(2_246_822_519);
            let [a, b, c, _] = (v ^ (v >> 13)).to_le_bytes();
            [a, b, c, 255]
        })
        .collect();
    let canvas = noisy.canvas();
    noisy.active_layer_mut().unwrap().write_canvas8(canvas, &px);
    let png = |png, smaller| {
        let options = Options {
            png,
            smaller,
            ..Options::default()
        };
        io::encoded_size(&noisy, ExportFormat::Png, options).unwrap()
    };
    let plain = |png| {
        let options = Options {
            png,
            ..Options::default()
        };
        size(ExportFormat::Png, options)
    };
    assert!(plain(PngLevel::Small) <= plain(PngLevel::Fast));
    assert!(png(PngLevel::Medium, true) < png(PngLevel::Small, false));
}

#[test]
fn an_indexed_png_keeps_its_holes() {
    let mut doc = Document::empty(600, 400);
    let mut layer = Layer::raster(doc.allocate_id(), "Spot");
    layer.write_canvas8(
        IRect::new(100, 100, 200, 200),
        &[[20, 160, 90, 255]; 40_000],
    );
    doc.insert_top(layer);
    let path = temp("indexed.png");
    let options = Options {
        smaller: true,
        colors: 16,
        ..Options::default()
    };
    io::export_with(&doc, &path, ExportFormat::Png, options).unwrap();
    assert_eq!(std::fs::read(&path).unwrap()[25], 3, "a palette");
    let back = io::open(&path).unwrap().doc;
    assert_eq!(apart(&doc, &back), 0.0);
}

#[test]
fn canvas_matte_and_metadata_choices_are_followed() {
    let mut doc = Document::empty(600, 400);
    doc.info.dpi = 300.0;
    let path = temp("canvas.png");
    let options = Options {
        resize: io::Resize::Percent(50),
        canvas: Some((400, 300)),
        transparency: false,
        matte: [10, 200, 30, 255],
        metadata: MetaKeep::None,
        ..Options::default()
    };
    io::export_with(&doc, &path, ExportFormat::Png, options).unwrap();
    let back = io::open(&path).unwrap().doc;
    assert_eq!((back.width, back.height), (400, 300));
    assert!(flatten(&back).iter().all(|p| *p == [10, 200, 30, 255]));
}

#[test]
fn a_flat_file_says_what_it_would_lose() {
    let mut doc = picture();
    for kind in [SaveKind::Jpeg, SaveKind::Png, SaveKind::Tiff, SaveKind::Bmp] {
        assert!(would_lose(&doc, kind).is_empty(), "{kind:?}");
    }
    doc.depth = Depth::Sixteen;
    assert_eq!(would_lose(&doc, SaveKind::Jpeg), ["bits per channel"]);
    assert!(would_lose(&doc, SaveKind::Png).is_empty());
    doc.depth = Depth::Eight;
    let layer = Layer::raster(doc.allocate_id(), "Second");
    doc.insert_top(layer);
    assert_eq!(would_lose(&doc, SaveKind::Png), ["layers"]);
    assert!(would_lose(&doc, SaveKind::Psd).is_empty());

    let mut clear = Document::empty(600, 400);
    let mut layer = Layer::raster(clear.allocate_id(), "Half");
    layer.write_canvas8(IRect::new(0, 0, 300, 400), &vec![[9, 9, 9, 255]; 120_000]);
    clear.insert_top(layer);
    assert_eq!(would_lose(&clear, SaveKind::Jpeg), ["transparency"]);
    assert!(would_lose(&clear, SaveKind::Png).is_empty());
}
