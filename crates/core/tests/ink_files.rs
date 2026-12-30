//! CMYK, Lab, Grayscale and Multichannel pictures in TIFF and PSD files: their
//! own numbers go out and come back.

#![allow(clippy::unwrap_used)]

mod ink_file;

use ink_file::{SPOT, above, apart, back, fill, picture, place, there_and_back, whole};
use photogon_core::doc::{ChannelKind, SheetInk};
use photogon_core::io::{self, ExportFormat, Options};
use photogon_core::mode::{ColorMode, ModeRequest};
use photogon_core::tile::Plane;
use photogon_core::{Depth, IRect};

#[test]
fn tiff_holds_inks_and_lab() {
    for (mode, tag) in [(ModeRequest::Cmyk, "cmyk"), (ModeRequest::Lab, "lab")] {
        for (depth, bits) in [(Depth::Eight, 8), (Depth::Sixteen, 16)] {
            for clear in [false, true] {
                let doc = picture(&mode, depth, clear);
                let name = format!("{tag}-{bits}{}.tif", if clear { "-clear" } else { "" });
                let o = Options::default();
                let again = there_and_back(&doc, &name, ExportFormat::Tiff, o);
                assert_eq!(again.info.mode, doc.info.mode, "{name}");
                assert_eq!(again.depth, depth, "{name}");
                assert_eq!(again.info.icc, doc.info.icc, "{name}");
                assert_eq!(again.background().is_some(), !clear, "{name}");
                let far = apart(&whole(&doc), &whole(&again));
                let step = if bits == 8 {
                    1.01 / 255.0
                } else {
                    2.0 / 32768.0
                };
                assert!(far <= step, "{name}: {far}");
            }
        }
    }
}

#[test]
fn tiff_holds_channels_next_to_the_colors() {
    for mode in [
        ModeRequest::Rgb,
        ModeRequest::Gray,
        ModeRequest::Cmyk,
        ModeRequest::Lab,
    ] {
        let mut doc = picture(&mode, Depth::Eight, false);
        let mut chosen = Plane::new(0u8);
        fill(&mut chosen, IRect::new(4, 4, 20, 20), 255);
        let mut ink = Plane::new(0u8);
        fill(&mut ink, IRect::new(10, 10, 30, 20), 200);
        doc.add_channel(Some("Chosen".into()), ChannelKind::Alpha, chosen.clone());
        doc.add_channel(Some("Orange".into()), SPOT, ink.clone());
        let label = doc.info.mode.label();
        let name = format!("channels-{}.tif", label.split(' ').next().unwrap());
        let again = there_and_back(&doc, &name, ExportFormat::Tiff, Options::default());
        assert_eq!(again.info.mode, doc.info.mode, "{label}");
        let area = doc.canvas();
        let found: Vec<_> = again
            .channels()
            .iter()
            .map(|c| (&*c.name, c.kind))
            .collect();
        assert_eq!(
            found,
            [("Chosen", ChannelKind::Alpha), ("Orange", SPOT)],
            "{label}"
        );
        let planes: Vec<_> = again
            .channels()
            .iter()
            .map(|c| c.plane.read_rect(area))
            .collect();
        assert_eq!(
            planes,
            [chosen.read_rect(area), ink.read_rect(area)],
            "{label}"
        );
        let far = apart(&whole(&doc), &whole(&again));
        assert!(far < 0.005, "{label}: {far}");
    }
}

#[test]
fn separate_channels_come_back_from_tiff_and_psd() {
    let mut doc = picture(&ModeRequest::Multichannel, Depth::Eight, false);
    let gold = SheetInk {
        color: [200, 160, 40, 255],
        solidity: 30,
    };
    let first = doc.root()[0];
    doc.layer_mut(first).unwrap().props.ink = Some(gold);
    doc.layer_mut(first).unwrap().props.name = "Gold".into();
    let tiff = there_and_back(&doc, "sheets.tif", ExportFormat::Tiff, Options::default());
    let path = place("sheets.psd");
    io::save(&doc, &path).unwrap();
    for again in [tiff, back(&path)] {
        assert_eq!(again.info.mode, ColorMode::Multichannel);
        assert_eq!(again.root().len(), doc.root().len());
        for (a, b) in doc.root().iter().zip(again.root()) {
            let (a, b) = (doc.layer(*a).unwrap(), again.layer(*b).unwrap());
            assert_eq!((&a.props.name, a.props.ink), (&b.props.name, b.props.ink));
            let area = doc.canvas();
            assert!(apart(&a.read_whole(area), &b.read_whole(area)) < 0.005);
        }
    }
}

#[test]
fn layered_inks_open_from_a_tiff_as_photoshop_writes_it() {
    let mut doc = picture(&ModeRequest::Cmyk, Depth::Eight, false);
    let id = above(&mut doc);
    let px = vec![[0.2, 1.0, 1.0, 1.0, 0.7]; 100];
    let rect = IRect::new(5, 5, 10, 10);
    doc.layer_mut(id).unwrap().write_whole(rect, &px);
    doc.add_channel(Some("Orange".into()), SPOT, Plane::new(90u8));
    let o = Options {
        tiff_layers: true,
        ..Options::default()
    };
    let path = place("layers.tif");
    io::export_with(&doc, &path, ExportFormat::Tiff, o).unwrap();
    // Without the project inside, only what Photoshop knows is left.
    let mut bytes = std::fs::read(&path).unwrap();
    let tag = 65_112u16.to_be_bytes();
    let list = u32::from_be_bytes(bytes[4..8].try_into().unwrap()) as usize;
    let at = (0..60)
        .map(|i| list + 2 + 12 * i)
        .find(|at| bytes[*at..at + 2] == tag);
    bytes[at.unwrap()..at.unwrap() + 2].copy_from_slice(&65_113u16.to_be_bytes());
    std::fs::write(&path, bytes).unwrap();
    let again = back(&path);
    assert_eq!(again.info.mode, ColorMode::Cmyk);
    assert_eq!(again.root().len(), 2);
    assert_eq!(again.channels().len(), 1);
    assert_eq!(again.channels()[0].plane.get(3, 3), 90);
    let far = apart(&whole(&doc), &whole(&again));
    assert!(far < 0.005, "{far}");
}

#[test]
fn a_psd_keeps_inks_and_lab_with_their_layers() {
    for (mode, tag) in [(ModeRequest::Cmyk, "cmyk"), (ModeRequest::Lab, "lab")] {
        for (depth, bits) in [(Depth::Eight, 8), (Depth::Sixteen, 16)] {
            let mut doc = picture(&mode, depth, false);
            let id = above(&mut doc);
            let last = if tag == "cmyk" { 0.7 } else { 1.0 };
            let px = vec![[0.3, 0.8, 0.6, 0.5, last]; 100];
            let layer = doc.layer_mut(id).unwrap();
            layer.write_whole(IRect::new(5, 5, 10, 10), &px);
            let path = place(&format!("{tag}-{bits}.psd"));
            io::save(&doc, &path).unwrap();
            let again = back(&path);
            assert_eq!((&again.info.mode, again.depth), (&doc.info.mode, depth));
            let far = apart(&whole(&doc), &whole(&again));
            assert!(
                far < if bits == 8 { 0.0045 } else { 1e-4 },
                "{tag} {bits}: {far}"
            );
        }
    }
}
