//! Seventeen documents that between them hold what a PSD can. With
//! `PHOTOGON_SAMPLE_DIR` set they are written there, each with its picture and
//! a list of its layers, for `scripts/verify-psd.py` to open in five other
//! programs. Without it only Photogon reads them back.

#![allow(clippy::unwrap_used)]

#[path = "for_others/drawn.rs"]
mod drawn;
#[path = "for_others/layers.rs"]
mod layers;
#[path = "for_others/pictures.rs"]
mod pictures;

use photogon_core::composite::flatten;
use photogon_core::doc::LayerKind;
use photogon_core::io::psd;
use photogon_core::mode::ModeRequest;
use photogon_core::{Depth, Document, LayerId};

fn in_mode(request: &ModeRequest) -> Document {
    let mut doc = layers::groups();
    assert!(doc.convert_mode(request).unwrap().is_empty());
    doc
}

fn at_depth(depth: Depth) -> Document {
    let mut doc = layers::plain();
    doc.set_depth(depth);
    doc
}

fn all() -> Vec<(&'static str, Document)> {
    vec![
        ("layers", layers::plain()),
        ("groups", layers::groups()),
        ("blend-modes", layers::blends()),
        ("masks", layers::masks()),
        ("vector-masks", layers::vector_masks()),
        ("smart-object", layers::smart()),
        ("type-point", drawn::point_type()),
        ("type-box", drawn::box_type()),
        ("shapes", drawn::shapes()),
        ("fills", drawn::fills()),
        ("adjustments", drawn::adjustments()),
        ("styles", drawn::styles()),
        ("rgb16", at_depth(Depth::Sixteen)),
        ("rgb32", at_depth(Depth::Float)),
        ("gray", in_mode(&ModeRequest::Gray)),
        ("cmyk", in_mode(&ModeRequest::Cmyk)),
        ("lab", in_mode(&ModeRequest::Lab)),
    ]
}

/// The layers from the bottom up, a group before what is in it: depth in the
/// tree, kind, visible, clipped, name and text, one to a line.
fn listing(doc: &Document) -> String {
    fn go(doc: &Document, ids: &[LayerId], deep: usize, out: &mut String) {
        for &id in ids {
            let p = &doc.layer(id).unwrap().props;
            let (kind, text) = match &p.kind {
                LayerKind::Raster => ("pixels", String::new()),
                LayerKind::Group { .. } => ("group", String::new()),
                LayerKind::Text(t) => ("type", t.text.replace('\n', "\\n")),
                LayerKind::Shape(_) => ("shape", String::new()),
                LayerKind::Adjustment(_) => ("adjustment", String::new()),
                LayerKind::Fill(_) => ("fill", String::new()),
                LayerKind::Smart(_) => ("smart", String::new()),
            };
            let (visible, clipped) = (u8::from(p.visible), u8::from(p.clipped));
            out.push_str(&format!(
                "{deep}\t{kind}\t{visible}\t{clipped}\t{:.2}\t{}\t{text}\n",
                p.opacity, p.name
            ));
            if let LayerKind::Group { children, .. } = &p.kind {
                go(doc, children, deep + 1, out);
            }
        }
    }
    let mut out = String::new();
    go(doc, doc.root(), 0, &mut out);
    out
}

fn furthest(a: &[[u8; 4]], b: &[[u8; 4]]) -> u8 {
    let pairs = a.iter().flatten().zip(b.iter().flatten());
    pairs.map(|(x, y)| x.abs_diff(*y)).max().unwrap_or(0)
}

#[test]
fn every_kind_of_document_is_written_whole() {
    let dir = std::env::var_os("PHOTOGON_SAMPLE_DIR").map(std::path::PathBuf::from);
    if let Some(dir) = &dir {
        std::fs::create_dir_all(dir).unwrap();
    }
    for (name, doc) in all() {
        let (bytes, warnings) = psd::to_bytes(&doc).unwrap();
        println!("{name}: {} bytes {warnings:?}", bytes.len());
        let back = psd::from_bytes(&bytes).unwrap().doc;
        // The background's name is the file's own.
        let rest = |doc: &Document| {
            listing(doc)
                .lines()
                .skip(1)
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        assert_eq!(rest(&back), rest(&doc), "{name}");
        let picture = flatten(&doc);
        let far = furthest(&picture, &flatten(&back));
        // A shape comes back as its outline, whose curves lie a few hundredths
        // of a pixel off; that can take one of a pixel's sample rows with it.
        let most = if name == "shapes" { 32 } else { 2 };
        assert!(far <= most, "{name}: {far}");
        if let Some(dir) = &dir {
            std::fs::write(dir.join(format!("{name}.psd")), &bytes).unwrap();
            std::fs::write(dir.join(format!("{name}.tsv")), listing(&back)).unwrap();
            let (w, h) = (doc.width, doc.height);
            let raw = picture.concat();
            let path = dir.join(format!("{name}.png"));
            image::save_buffer(path, &raw, w, h, image::ExtendedColorType::Rgba8).unwrap();
        }
    }
}
