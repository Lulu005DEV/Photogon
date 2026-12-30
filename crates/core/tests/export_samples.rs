//! Writes one file of each export format into `PHOTOGON_SAMPLE_DIR`, so other
//! programs can be pointed at them (`scripts/verify-exports.py`). Does nothing
//! when the variable is not set.

#![allow(clippy::unwrap_used)]

use photogon_core::color::TRANSPARENT;
use photogon_core::doc::{Layer, LayerKind, ShapeKind, ShapeSpec, StrokeStyle};
use photogon_core::io::{ExportFormat, Options, Resize, export_with, save};
use photogon_core::tile::Pixels;
use photogon_core::vector::render_shape;
use photogon_core::{Document, IRect};

/// A blue-to-green gradient with a see-through hole, and a red box on top.
fn sample() -> Document {
    let (w, h) = (160usize, 100usize);
    let mut doc = Document::empty(w as u32, h as u32);
    doc.info.dpi = 144.0;
    let mut ground = Layer::raster(doc.allocate_id(), "Gradient");
    let pixels: Vec<[u8; 4]> = (0..w * h)
        .map(|i| [20, (i % w * 255 / w) as u8, (i / w * 255 / h) as u8, 255])
        .collect();
    ground.write_canvas8(IRect::new(0, 0, w as i32, h as i32), &pixels);
    let hole = IRect::new(10, 10, 30, 20);
    ground.write_canvas8(hole, &vec![TRANSPARENT; hole.area()]);
    doc.insert_top(ground);
    let spec = ShapeSpec {
        kind: ShapeKind::Ellipse,
        width: 60.0,
        height: 40.0,
        fill: Some([255, 0, 0, 255]),
        stroke: Some(StrokeStyle::solid([255, 255, 255, 255], 4.0)),
        ..ShapeSpec::default()
    };
    let mut layer = Layer::new(
        doc.allocate_id(),
        "Ellipse",
        LayerKind::Shape(Box::new(spec.clone())),
    );
    layer.props.offset = (80, 40);
    layer.pixels = Pixels::from_u8(render_shape(&spec), doc.depth);
    doc.insert_top(layer);
    doc
}

#[test]
fn write_samples() {
    let Some(dir) = std::env::var_os("PHOTOGON_SAMPLE_DIR") else {
        return;
    };
    let dir = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&dir).unwrap();
    let doc = sample();
    let formats = [
        ExportFormat::Tiff,
        ExportFormat::Gif,
        ExportFormat::Bmp,
        ExportFormat::Tga,
        ExportFormat::Avif(85),
        ExportFormat::Pdf,
        ExportFormat::Svg,
    ];
    for format in formats {
        let path = dir.join(format!("export.{}", format.extension()));
        export_with(&doc, &path, format, Options::default()).unwrap();
    }
    let half = Options {
        resize: Resize::Percent(50),
        ..Options::default()
    };
    export_with(&doc, &dir.join("half.png"), ExportFormat::Png, half).unwrap();
    export_with(&doc, &dir.join("half.svg"), ExportFormat::Svg, half).unwrap();
    save(&doc, &dir.join("layers.psb")).unwrap();
    animated(&dir);
}

/// Three frames: the gradient alone for 100 ms, the ellipse added for 300 ms,
/// the ellipse moved for 500 ms. Plays three times.
fn animated(dir: &std::path::Path) {
    let mut doc = sample();
    let ellipse = doc.root()[1];
    let show = |doc: &mut Document, on: bool, offset: (i32, i32)| {
        let layer = doc.layer_mut(ellipse).unwrap();
        layer.props.visible = on;
        layer.props.offset = offset;
    };
    show(&mut doc, false, (80, 40));
    doc.add_frame(usize::MAX, 100);
    show(&mut doc, true, (80, 40));
    doc.add_frame(usize::MAX, 300);
    show(&mut doc, true, (20, 10));
    doc.add_frame(usize::MAX, 500);
    doc.set_loops(Some(3));
    let plain = Options::default();
    export_with(
        &doc,
        &dir.join("animated.gif"),
        ExportFormat::GifAnimated,
        plain,
    )
    .unwrap();
    let lossless = ExportFormat::WebpAnimatedLossless;
    export_with(&doc, &dir.join("animated-lossless.webp"), lossless, plain).unwrap();
    let lossy = ExportFormat::WebpAnimatedLossy(80.0);
    export_with(&doc, &dir.join("animated-lossy.webp"), lossy, plain).unwrap();
}
