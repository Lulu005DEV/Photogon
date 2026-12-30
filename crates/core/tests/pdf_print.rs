//! PDFs for printers: CMYK, Lab and spot colors stay what they are. With
//! PHOTOGON_PDF_OUT set the files are kept there, for other programs to read.

#![allow(clippy::unwrap_used)]

use photogon_core::doc::ChannelKind;
use photogon_core::io::{ExportFormat, Options, PdfPage, export_with};
use photogon_core::mode::ModeRequest;
use photogon_core::{Depth, Document, IRect, Plane};

/// Three bars of ink and a band without anything.
fn inks(depth: Depth) -> Document {
    let mut doc = Document::new(60, 40, Some([255; 4]));
    doc.set_depth(depth);
    doc.convert_mode(&ModeRequest::Cmyk).unwrap();
    let all = doc.canvas();
    let px: Vec<_> = (0..all.area() as i32)
        .map(|i| match i % 60 / 20 {
            0 => [0.2, 1.0, 1.0, 1.0, 1.0],
            1 => [1.0, 0.4, 0.8, 1.0, 1.0],
            _ => [1.0, 1.0, 1.0, 1.0, 0.0],
        })
        .collect();
    doc.active_layer_mut().unwrap().write_whole(all, &px);
    doc
}

fn spot(doc: &mut Document, name: &str, color: [u8; 4]) {
    let kind = ChannelKind::Spot {
        color,
        solidity: 100,
    };
    let mut plane = Plane::new(0);
    let area = IRect::new(0, 10, 60, 10);
    plane.write_rect(area, &vec![255; area.area()]);
    doc.add_channel(Some(name.into()), kind, plane);
}

fn pdf(doc: &Document, name: &str, pdf_x4: bool) -> String {
    let options = Options {
        pdf: PdfPage {
            x4: pdf_x4,
            ..PdfPage::default()
        },
        ..Default::default()
    };
    let kept = std::env::var_os("PHOTOGON_PDF_OUT");
    let folder = kept.clone().map_or_else(std::env::temp_dir, Into::into);
    let path = folder.join(format!("photogon-{name}"));
    let notes = export_with(doc, &path, ExportFormat::Pdf, options).unwrap();
    assert!(notes.iter().all(|n| !n.contains("RGB")), "{notes:?}");
    let bytes = std::fs::read(&path).unwrap();
    if kept.is_none() {
        std::fs::remove_file(&path).unwrap();
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

#[test]
fn a_cmyk_picture_with_a_spot_ink_is_one_image_of_five_inks() {
    let mut doc = inks(Depth::Eight);
    spot(&mut doc, "Orange 7", [240, 120, 20, 255]);
    let text = pdf(&doc, "cmyk-spot-x4.pdf", true);
    for part in [
        "%PDF-1.6",
        "/DeviceN",
        "/Orange#207",
        "/NChannel",
        "/GTS_PDFX",
        "(FOGRA39)",
        "PDF/X-4</pdfxid",
        "/TrimBox",
        "/Trapped /False",
        "/DeviceCMYK",
    ] {
        assert!(text.contains(part), "{part} is missing");
    }
    assert!(!text.contains("/DeviceRGB"));
}

#[test]
fn every_kind_of_picture_can_be_printed() {
    let deep = pdf(&inks(Depth::Sixteen), "cmyk-16.pdf", false);
    assert!(deep.contains("/BitsPerComponent 16") && deep.contains("/ICCBased"));
    let mut rgb = Document::new(60, 40, Some([200, 60, 40, 255]));
    spot(&mut rgb, "Varnish", [0, 200, 80, 255]);
    let text = pdf(&rgb, "rgb-spot-x4.pdf", true);
    for part in [
        "/Separation",
        "/OP true",
        "/OPM 1",
        "/ICCBased",
        "/GTS_PDFX",
    ] {
        assert!(text.contains(part), "{part} is missing");
    }
    let mut lab = Document::new(60, 40, Some([200, 60, 40, 255]));
    lab.convert_mode(&ModeRequest::Lab).unwrap();
    assert!(pdf(&lab, "lab.pdf", false).contains("/Lab"));
    let mut sheets = inks(Depth::Eight);
    sheets.convert_mode(&ModeRequest::Multichannel).unwrap();
    let first = sheets.root()[0];
    sheets.layer_mut(first).unwrap().props.name = "Gold".into();
    let text = pdf(&sheets, "multichannel-x4.pdf", true);
    assert!(text.contains("/DeviceN") && text.contains("/Magenta") && text.contains("/Gold"));
    let mut gray = Document::new(60, 40, Some([90, 90, 90, 255]));
    gray.convert_mode(&ModeRequest::Gray).unwrap();
    assert!(pdf(&gray, "gray-x4.pdf", true).contains("/DeviceGray"));
}

#[test]
fn clear_parts_stay_clear() {
    let mut doc = inks(Depth::Eight);
    let area = IRect::new(0, 0, 60, 12);
    let clear = vec![[0.0; 5]; area.area()];
    doc.active_layer_mut().unwrap().write_whole(area, &clear);
    let text = pdf(&doc, "cmyk-clear-x4.pdf", true);
    assert!(text.contains("/SMask") && text.contains("/Transparency"));
}

#[test]
fn bleed_and_crop_marks_stand_round_the_picture() {
    // 210 × 297 mm at 100 pixels per inch, with 3 mm more on every side.
    let mut doc = Document::new(850, 1193, Some([20, 90, 200, 255]));
    doc.info.dpi = 100.0;
    let o = Options {
        pdf: PdfPage {
            x4: false,
            bleed: 3.0,
            crop_marks: true,
        },
        ..Options::default()
    };
    let path = std::env::temp_dir().join(format!("photogon-marks-{}.pdf", std::process::id()));
    export_with(&doc, &path, ExportFormat::Pdf, o).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    if let Ok(keep) = std::env::var("PHOTOGON_SAMPLE_DIR") {
        std::fs::write(std::path::Path::new(&keep).join("marks.pdf"), &bytes).unwrap();
    }
    std::fs::remove_file(&path).unwrap();
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let side = |name: &str| -> Vec<f32> {
        let at = text.find(name).unwrap() + name.len();
        let end = at + text[at..].find(']').unwrap();
        let inside = text[at..end].trim().trim_start_matches('[');
        inside
            .split_whitespace()
            .map(|v| v.parse().unwrap())
            .collect()
    };
    let (media, bleed, trim) = (side("/MediaBox"), side("/BleedBox"), side("/TrimBox"));
    assert!(
        (trim[2] - trim[0] - 595.0).abs() < 1.0,
        "A4 across: {trim:?}"
    );
    assert!((trim[0] - bleed[0] - 8.504).abs() < 0.01, "3 mm: {bleed:?}");
    assert!((bleed[2] - bleed[0] - 612.0).abs() < 0.01);
    assert!((media[2] - bleed[2] - 26.0).abs() < 0.01, "{media:?}");
    assert_eq!(text.matches(" l\n").count(), 8, "eight marks");
}
