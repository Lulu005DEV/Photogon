//! What a file held that Photogon does not understand is written back while
//! its layer is as it was, and named when it is not.

#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use photogon_core::adjust::Adjustment;
use photogon_core::doc::kept::{Kept, KeptFile, KeptLayer};
use photogon_core::doc::{PathCmd, TextPath, TextSpec};
use photogon_core::io::{self, SaveKind, SaveTarget, psd, save_target};
use photogon_core::{Document, IRect, Layer, LayerId, LayerKind};

/// A file as opened, with a block nobody knows in a layer and one for the
/// whole file.
fn odd() -> (Document, LayerId) {
    let mut d = Document::new(40, 30, Some([255; 4]));
    let mut layer = Layer::raster(d.allocate_id(), "Odd one");
    layer.write_canvas8(IRect::new(5, 5, 10, 10), &[[1, 2, 3, 255]; 100]);
    d.insert_top(layer);
    let (bytes, _) = psd::to_bytes(&d).unwrap();
    let mut d = psd::from_bytes(&bytes).unwrap().doc;
    let find = |l: &&Layer| l.props.name == "Odd one";
    let id = d.layers().find(find).unwrap().id;
    let Kept(file) = d.extras.kept.clone().unwrap();
    let mut file = KeptFile::clone(&file);
    let own = file.layers.get_mut(&id).unwrap();
    own.blocks.push((*b"zzzz", b"layer secret".to_vec()));
    file.blocks.push((*b"yyyy", b"file secret!".to_vec()));
    d.extras.kept = Some(Kept(Arc::new(file)));
    (d, id)
}

fn holds(bytes: &[u8], what: &[u8]) -> bool {
    bytes.windows(what.len()).any(|w| w == what)
}

#[test]
fn unknown_parts_are_written_back() {
    let (d, _) = odd();
    let (bytes, warnings) = psd::to_bytes(&d).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(holds(&bytes, b"8BIMzzzz\0\0\0\x0clayer secret"));
    assert!(holds(&bytes, b"8BIMyyyy\0\0\0\x0cfile secret!"));
}

#[test]
fn a_changed_layer_loses_them_and_the_warning_says_which() {
    let (mut d, id) = odd();
    let layer = d.layer_mut(id).unwrap();
    layer.write_canvas8(IRect::new(5, 5, 2, 2), &[[200, 2, 3, 255]; 4]);
    let (bytes, warnings) = psd::to_bytes(&d).unwrap();
    assert!(!holds(&bytes, b"layer secret"));
    assert!(holds(&bytes, b"file secret!"));
    let said = |w: &String| w.contains("Odd one") && w.contains("zzzz");
    assert!(warnings.iter().any(said), "{warnings:?}");
}

#[test]
fn a_new_name_or_place_does_not_change_what_is_inside() {
    let (mut d, id) = odd();
    let layer = d.layer_mut(id).unwrap();
    layer.props.name = "Another name".into();
    layer.props.opacity = 0.5;
    let (bytes, warnings) = psd::to_bytes(&d).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(holds(&bytes, b"layer secret"));
}

/// The number of the tag that holds Photogon's own project, as it is written.
const PROJECT: [u8; 2] = 65_112u16.to_be_bytes();

#[test]
fn a_tiff_holds_the_layers_the_way_a_psd_does() {
    let (d, id) = odd();
    let path = std::env::temp_dir().join(format!("photogon-kept-{}.tif", std::process::id()));
    let mut target = SaveTarget::new(SaveKind::Tiff);
    target.options.tiff_layers = true;
    save_target(&d, &path, &target).unwrap();
    let mut bytes = std::fs::read(&path).unwrap();
    assert!(holds(
        &bytes,
        b"Adobe Photoshop Document Data Block\08BIMLayr"
    ));
    // Without Photogon's own copy of the layers, they come from there.
    let at = bytes
        .windows(4)
        .rposition(|w| w[..2] == PROJECT && w[2..] == [0, 7]);
    let at = at.unwrap();
    bytes[at + 1] += 1;
    std::fs::write(&path, &bytes).unwrap();
    let back = io::open(&path).unwrap().doc;
    std::fs::remove_file(&path).unwrap();
    let find = |l: &&Layer| l.props.name == "Odd one";
    let layer = back.layers().find(find).unwrap();
    assert_eq!(layer.pixel_bounds(), d.layer(id).unwrap().pixel_bounds());
    assert_eq!(back.layers().count(), 2);
}

/// Made by turning a file of Photogon's round with `psdtags`, another
/// program's reader and writer for such files.
#[test]
fn a_tiff_with_the_small_end_first_opens_with_its_layers() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/layers-little.tif"
    );
    let doc = io::open(std::path::Path::new(path)).unwrap().doc;
    let kind = |name: &str| {
        let found = doc.layers().find(|l| l.props.name == name);
        &found.unwrap_or_else(|| panic!("no {name}")).props.kind
    };
    assert!(matches!(kind("Masked"), LayerKind::Raster));
    assert!(matches!(kind("Group 1"), LayerKind::Group { .. }));
    assert!(matches!(kind("Smart"), LayerKind::Smart(s) if doc.source(s.source).is_some()));
    assert!(matches!(kind("Disc"), LayerKind::Shape(s) if s.stroke.is_some()));
    let threshold = Adjustment::Threshold { level: 90 };
    assert!(matches!(kind("Threshold 1"), LayerKind::Adjustment(a) if **a == threshold));
    let masked = doc.layers().find(|l| l.props.name == "Masked").unwrap();
    assert_eq!(masked.pixels.get8(20, 10), [0, 0, 90, 255]);
    assert_eq!(masked.mask.as_ref().unwrap().get(30, 20), 40);
}

/// Two texts from a file, one of them on a path.
fn two_texts() -> (Document, LayerId) {
    let mut d = Document::new(60, 40, Some([255; 4]));
    let mut file = KeptFile {
        mode: 3,
        bits: 8,
        size: (60, 40),
        blocks: vec![(*b"Txt2", b"paths of all texts".to_vec())],
        ..KeptFile::default()
    };
    let path = TextPath {
        commands: vec![PathCmd::Move([0.0, 0.0]), PathCmd::Line([50.0, 0.0])],
        start: 0.0,
        flip: false,
        dynamic: None,
    };
    let mut last = None;
    for (name, on_path) in [("Along", Some(path)), ("Plain", None)] {
        let spec = TextSpec {
            text: name.into(),
            on_path,
            ..TextSpec::default()
        };
        let kind = LayerKind::Text(Box::new(spec));
        let layer = Layer::new(d.allocate_id(), name, kind);
        let blocks = vec![(*b"TySh", format!("old {name}!").into_bytes())];
        let was = layer.clone();
        file.layers.insert(layer.id, KeptLayer { was, blocks });
        last = Some(d.insert_top(layer));
    }
    d.extras.kept = Some(Kept(Arc::new(file)));
    (d, last.unwrap())
}

#[test]
fn a_changed_text_takes_the_path_of_another_with_it_and_says_so() {
    let (mut d, plain) = two_texts();
    let (bytes, warnings) = psd::to_bytes(&d).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(holds(&bytes, b"paths of all texts") && holds(&bytes, b"old Along!"));
    if let LayerKind::Text(spec) = &mut d.layer_mut(plain).unwrap().props.kind {
        spec.text = "Changed".into();
    }
    let (bytes, warnings) = psd::to_bytes(&d).unwrap();
    assert!(!holds(&bytes, b"paths of all texts") && !holds(&bytes, b"old Along!"));
    let said = |w: &String| w.contains("Text on a path") && w.contains("Along");
    assert!(warnings.iter().any(said), "{warnings:?}");
}
