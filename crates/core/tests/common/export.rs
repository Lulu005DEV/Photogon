//! Helpers for the export tests.

use photogon_core::color::TRANSPARENT;
use photogon_core::doc::{Layer, LayerKind, ShapeKind, ShapeSpec};
use photogon_core::io::{ExportFormat, Options, export, export_with, open};
use photogon_core::tile::Pixels;
use photogon_core::vector::render_shape;
use photogon_core::{Document, IRect};

pub fn sample() -> Document {
    let mut doc = Document::new(120, 90, Some([200, 40, 40, 255]));
    let hole = IRect::new(10, 10, 20, 20);
    let layer = doc.active_layer_mut().unwrap();
    layer.write_canvas8(hole, &vec![TRANSPARENT; hole.area()]);
    doc
}

pub fn temp(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("photogon-exp-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

pub fn written(doc: &Document, format: ExportFormat, options: Options) -> (Vec<u8>, Vec<String>) {
    // Tests run side by side, so every file gets a name of its own.
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = temp(&format!("written-{n}.{}", format.extension()));
    let notes = export_with(doc, &path, format, options).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    (bytes, notes)
}

pub fn round_trip(format: ExportFormat) -> Document {
    let path = temp(&format!("rt.{}", format.extension()));
    export(&sample(), &path, format).unwrap();
    let doc = open(&path).unwrap().doc;
    std::fs::remove_file(&path).unwrap();
    doc
}

pub fn shape_layer(doc: &mut Document, spec: ShapeSpec) {
    let mut layer = Layer::new(
        doc.allocate_id(),
        "Box",
        LayerKind::Shape(Box::new(spec.clone())),
    );
    layer.pixels = Pixels::from_u8(render_shape(&spec), doc.depth);
    doc.insert_top(layer);
}

pub fn red_box() -> ShapeSpec {
    ShapeSpec {
        kind: ShapeKind::Rectangle { radius: 0.0 },
        width: 40.0,
        height: 30.0,
        fill: Some([255, 0, 0, 255]),
        ..ShapeSpec::default()
    }
}
