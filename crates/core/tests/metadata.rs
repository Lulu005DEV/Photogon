//! Print resolution, EXIF, XMP, IPTC and the colour profile through every
//! file format that can hold them.

#![allow(clippy::unwrap_used)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use photogon_core::doc::{DocInfo, Metadata};
use photogon_core::history::History;
use photogon_core::io::{ExportFormat, Options, export_with, open, project, psd};
use photogon_core::{Document, IRect};

const XMP: &[u8] = b"<x:xmpmeta xmlns:x='adobe:ns:meta/'><title>Photogon</title></x:xmpmeta>";
const IPTC: &[u8] = b"\x1c\x02\x78\x00\x05Hello";
/// A real profile: files carrying one that cannot be read have it dropped.
fn icc() -> Vec<u8> {
    // The profile holds the time it was made, to the second, so it is made
    // once; two calls either side of a tick of the clock would not match.
    static BYTES: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    BYTES
        .get_or_init(|| photogon_core::cms::Profile::display_p3().bytes().to_vec())
        .clone()
}

/// A little-endian EXIF block: Make "Acme" and the given orientation.
fn exif(orientation: u8) -> Vec<u8> {
    let mut b = b"II*\0".to_vec();
    b.extend_from_slice(&8u32.to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    for (tag, kind, count, value) in [
        (0x010Fu16, 2u16, 5u32, 38u32),
        (0x0112, 3, 1, u32::from(orientation)),
    ] {
        b.extend_from_slice(&tag.to_le_bytes());
        b.extend_from_slice(&kind.to_le_bytes());
        b.extend_from_slice(&count.to_le_bytes());
        b.extend_from_slice(&value.to_le_bytes());
    }
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(b"Acme\0");
    b
}

fn tagged(width: u32, height: u32, orientation: u8) -> Document {
    let mut doc = Document::new(width, height, Some([30, 90, 200, 255]));
    doc.info = DocInfo {
        dpi: 300.0,
        meta: Arc::new(Metadata {
            exif: exif(orientation),
            xmp: XMP.to_vec(),
            iptc: IPTC.to_vec(),
        }),
        icc: Some(Arc::new(icc())),
        ..DocInfo::default()
    };
    doc
}

fn round_trip(doc: &Document, format: ExportFormat, options: Options) -> Document {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!("photogon-meta-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let n = COUNT.fetch_add(1, Ordering::Relaxed);
    let path = dir.join(format!("{n}.{}", format.extension()));
    export_with(doc, &path, format, options).unwrap();
    let back = open(&path).unwrap().doc;
    std::fs::remove_file(&path).unwrap();
    back
}

fn on() -> Options {
    Options::default()
}

#[test]
fn png_keeps_everything_it_can() {
    let back = round_trip(&tagged(64, 48, 1), ExportFormat::Png, on());
    assert!((back.info.dpi - 300.0).abs() < 0.01, "{}", back.info.dpi);
    assert_eq!(back.info.meta.xmp, XMP);
    assert_eq!(back.info.meta.exif, exif(1));
    assert_eq!(
        back.info.icc.as_deref().map(Vec::as_slice),
        Some(icc().as_slice())
    );
}

#[test]
fn jpeg_keeps_everything() {
    let back = round_trip(&tagged(64, 48, 1), ExportFormat::Jpeg(90), on());
    assert!((back.info.dpi - 300.0).abs() < 0.01, "{}", back.info.dpi);
    assert_eq!(back.info.meta.xmp, XMP);
    assert_eq!(back.info.meta.iptc, IPTC);
    assert_eq!(back.info.meta.exif, exif(1));
    assert_eq!(
        back.info.icc.as_deref().map(Vec::as_slice),
        Some(icc().as_slice())
    );
}

#[test]
fn tiff_keeps_resolution_xmp_iptc_and_profile_but_not_exif() {
    let back = round_trip(&tagged(64, 48, 1), ExportFormat::Tiff, on());
    assert!((back.info.dpi - 300.0).abs() < 0.01, "{}", back.info.dpi);
    assert_eq!(back.info.meta.xmp, XMP);
    assert_eq!(back.info.meta.iptc, IPTC);
    assert_eq!(
        back.info.icc.as_deref().map(Vec::as_slice),
        Some(icc().as_slice())
    );
    assert!(back.info.meta.exif.is_empty());
}

#[test]
fn leaving_metadata_out_still_keeps_resolution_and_profile() {
    for format in [
        ExportFormat::Png,
        ExportFormat::Jpeg(90),
        ExportFormat::Tiff,
    ] {
        let back = round_trip(
            &tagged(32, 32, 1),
            format,
            Options {
                metadata: photogon_core::io::MetaKeep::None,
                ..Options::default()
            },
        );
        assert!(back.info.meta.is_empty(), "{format:?}");
        assert!((back.info.dpi - 300.0).abs() < 0.01, "{format:?}");
        assert!(back.info.icc.is_some(), "{format:?}");
    }
}

#[test]
fn a_rotated_photo_opens_upright_and_says_so() {
    // Orientation 6 means "turn 90 degrees clockwise to view".
    let back = round_trip(&tagged(64, 48, 6), ExportFormat::Jpeg(90), on());
    assert_eq!((back.width, back.height), (48, 64));
    assert_eq!(
        photogon_core::io::meta::exif::orientation(&back.info.meta.exif),
        1
    );
    assert_eq!(
        back.info.meta.exif.len(),
        exif(6).len(),
        "nothing else changed"
    );
}

#[test]
fn pictures_without_tags_open_at_72_dpi() {
    let doc = Document::new(20, 20, Some([1, 2, 3, 255]));
    let back = round_trip(&doc, ExportFormat::Png, on());
    assert!((back.info.dpi - 72.0).abs() < 0.01);
    assert!(back.info.meta.is_empty() && back.info.icc.is_none());
}

#[test]
fn project_files_keep_resolution_metadata_and_profile() {
    let doc = tagged(40, 30, 1);
    let loaded = project::from_bytes(&project::to_bytes(&doc).unwrap()).unwrap();
    assert_eq!(loaded.doc.info, doc.info);
}

#[test]
fn psd_keeps_resolution_xmp_exif_iptc_and_profile() {
    let doc = tagged(40, 30, 1);
    let (bytes, warnings) = psd::to_bytes(&doc).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let back = psd::from_bytes(&bytes).unwrap();
    assert!(back.warnings.is_empty(), "{:?}", back.warnings);
    assert!((back.doc.info.dpi - 300.0).abs() < 0.01);
    assert_eq!(back.doc.info.meta.xmp, XMP);
    assert_eq!(back.doc.info.meta.exif, exif(1));
    assert_eq!(back.doc.info.meta.iptc, IPTC);
    assert_eq!(
        back.doc.info.icc.as_deref().map(Vec::as_slice),
        Some(icc().as_slice())
    );
}

#[test]
fn changing_the_resolution_is_one_undo_step() {
    let mut doc = tagged(20, 20, 1);
    let mut history = History::default();
    let before = doc.clone();
    doc.info.dpi = 150.0;
    assert!(history.commit("Resolution", &before, &doc));
    assert!(history.undo(&mut doc));
    assert_eq!(doc.info.dpi, 300.0);
    assert!(history.redo(&mut doc));
    assert_eq!(doc.info.dpi, 150.0);
    let idle = doc.clone();
    assert!(
        !history.commit("Nothing", &idle, &doc),
        "no change, no step"
    );
    doc.layer_mut(doc.active.unwrap())
        .unwrap()
        .write_canvas8(IRect::new(0, 0, 1, 1), &[[9, 9, 9, 255]]);
}

#[test]
fn a_profile_that_cannot_describe_rgb_is_dropped_with_a_warning() {
    let press = photogon_core::cms::Profile::press_cmyk().unwrap();
    for (bytes, expect) in [
        (press.bytes().to_vec(), "for another kind of color"),
        (b"garbage".to_vec(), "could not be read"),
    ] {
        let mut doc = tagged(8, 8, 1);
        doc.info.icc = Some(Arc::new(bytes));
        let path = std::env::temp_dir().join(format!("photogon-badicc-{}.png", std::process::id()));
        export_with(&doc, &path, ExportFormat::Png, on()).unwrap();
        let back = open(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert!(back.doc.info.icc.is_none());
        assert!(
            back.warnings.iter().any(|w| w.contains(expect)),
            "{:?}",
            back.warnings
        );
    }
}
