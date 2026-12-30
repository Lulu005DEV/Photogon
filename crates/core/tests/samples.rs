//! Writes sample files for `scripts/verify-samples.py`, which reads them back
//! with other programs (Pillow, tifffile, OpenCV). Does nothing unless
//! `PHOTOGON_SAMPLE_DIR` names a folder.

#![allow(clippy::unwrap_used)]

use std::path::Path;
use std::sync::Arc;

use photogon_core::doc::{DocInfo, Metadata};
use photogon_core::io::{ExportFormat, Options, export_with, psd};
use photogon_core::mode::ModeRequest;
use photogon_core::{Depth, Document};

const W: u32 = 64;
const H: u32 = 48;

fn gradient(depth: Depth) -> Document {
    let mut doc = Document::new(W, H, Some([255; 4]));
    doc.set_depth(depth);
    let canvas = doc.canvas();
    let pixels: Vec<[f32; 4]> = (0..H)
        .flat_map(|y| (0..W).map(move |x| [x as f32 / 63.0, y as f32 / 47.0, 0.5, 1.0]))
        .collect();
    if let Some(layer) = doc.active_layer_mut() {
        layer.write_canvas(canvas, &pixels);
    }
    doc.info = DocInfo {
        dpi: 300.0,
        meta: Arc::new(Metadata {
            exif: exif(),
            xmp: b"<x:xmpmeta xmlns:x='adobe:ns:meta/'>Photogon</x:xmpmeta>".to_vec(),
            iptc: b"\x1c\x02\x78\x00\x05Hello".to_vec(),
        }),
        icc: Some(Arc::new(
            photogon_core::cms::Profile::display_p3().bytes().to_vec(),
        )),
        ..DocInfo::default()
    };
    doc
}

/// Little-endian EXIF with Make "Acme" and orientation 1.
fn exif() -> Vec<u8> {
    let mut b = b"II*\0".to_vec();
    b.extend_from_slice(&8u32.to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    for (tag, kind, count, value) in [(0x010Fu16, 2u16, 5u32, 38u32), (0x0112, 3, 1, 1)] {
        b.extend_from_slice(&tag.to_le_bytes());
        b.extend_from_slice(&kind.to_le_bytes());
        b.extend_from_slice(&count.to_le_bytes());
        b.extend_from_slice(&value.to_le_bytes());
    }
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(b"Acme\0");
    b
}

fn write(dir: &Path, name: &str, doc: &Document, format: ExportFormat) {
    let notes = export_with(doc, &dir.join(name), format, Options::default()).unwrap();
    println!("{name}: {notes:?}");
}

#[test]
fn write_sample_files() {
    let Some(dir) = std::env::var_os("PHOTOGON_SAMPLE_DIR") else {
        return;
    };
    let dir = Path::new(&dir);
    std::fs::create_dir_all(dir).unwrap();
    let (d8, d16, d32) = (
        gradient(Depth::Eight),
        gradient(Depth::Sixteen),
        gradient(Depth::Float),
    );
    write(dir, "gradient8.png", &d8, ExportFormat::Png);
    write(dir, "gradient16.png", &d16, ExportFormat::Png);
    write(dir, "gradient8.jpg", &d8, ExportFormat::Jpeg(95));
    write(dir, "gradient8.tif", &d8, ExportFormat::Tiff);
    write(dir, "gradient16.tif", &d16, ExportFormat::Tiff);
    write(dir, "gradient32.tif", &d32, ExportFormat::Tiff);
    write(dir, "gradient32.exr", &d32, ExportFormat::Exr);
    write(dir, "gradient32.hdr", &d32, ExportFormat::Hdr);
    for (name, depth) in [("cmyk8", Depth::Eight), ("cmyk16", Depth::Sixteen)] {
        let mut doc = gradient(depth);
        doc.info.icc = None;
        doc.convert_mode(&ModeRequest::Cmyk).unwrap();
        write(dir, &format!("{name}.tif"), &doc, ExportFormat::Tiff);
        write(dir, &format!("{name}-rgb.png"), &doc, ExportFormat::Png);
    }
    let (bytes, warnings) = psd::to_bytes(&d8).unwrap();
    std::fs::write(dir.join("gradient8.psd"), bytes).unwrap();
    println!("psd: {warnings:?}");
}
