//! Editable text through a PSD file: styles, paragraphs, boxes, and what has
//! to stay as pixels.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use kurbo::Affine;
use photogon_core::doc::{
    CharStyle, Document, Layer, LayerKind, ParaStyle, PathCmd, Script, TextAlign, TextPath,
    TextSpec, TextWarp, WarpStyle,
};
use photogon_core::io::psd::{from_bytes, to_bytes};
use photogon_core::text::FontLibrary;
use photogon_core::transform::{Quality, transform_layer};

fn text_doc(spec: TextSpec) -> Document {
    let mut lib = common::fonts();
    let mut doc = Document::new(400, 240, Some([255; 4]));
    let id = doc.allocate_id();
    let mut layer = Layer::new(id, "Words", LayerKind::Text(Box::new(spec.clone())));
    layer.pixels = photogon_core::Pixels::from_u8(lib.render(&spec), doc.depth);
    doc.insert_top(layer);
    doc
}

fn rich() -> TextSpec {
    let mut s = TextSpec {
        text: "Hello big world\nSecond line here".into(),
        family: "Outfit".into(),
        size: 28.0,
        color: [20, 40, 160, 255],
        transform: [1.0, 0.0, 0.0, 1.0, 30.0, 70.0],
        ..TextSpec::default()
    };
    s.style_range(
        6..9,
        &CharStyle {
            bold: Some(true),
            size: Some(40.0),
            color: Some([200, 0, 0, 255]),
            ..CharStyle::default()
        },
    );
    s.style_range(
        10..15,
        &CharStyle {
            underline: Some(true),
            script: Some(Script::Super),
            ..CharStyle::default()
        },
    );
    s.set_para(1, |p| {
        *p = ParaStyle {
            align: Some(TextAlign::Right),
            indent_left: 12.0,
            space_before: 6.0,
            ..ParaStyle::default()
        }
    });
    s
}

fn words(doc: &Document) -> &Layer {
    doc.layers().find(|l| l.props.name == "Words").unwrap()
}

fn text_of(doc: &Document) -> &TextSpec {
    match &words(doc).props.kind {
        LayerKind::Text(s) => s,
        other => panic!("not text: {:?}", std::mem::discriminant(other)),
    }
}

#[test]
fn rich_text_comes_back_editable_with_its_styles() {
    let original = rich();
    let doc = text_doc(original.clone());
    let (bytes, _) = to_bytes(&doc).unwrap();
    let loaded = from_bytes(&bytes).unwrap();
    let back = text_of(&loaded.doc);
    assert_eq!(back.text, original.text);
    assert_eq!(back.family, "Outfit");
    assert_eq!(back.size, 28.0);
    assert_eq!(back.color, [20, 40, 160, 255]);
    for i in 0..original.char_count() {
        let (a, b) = (original.filled_at(i), back.filled_at(i));
        assert_eq!(a.bold, b.bold, "bold at {i}");
        assert_eq!(a.size, b.size, "size at {i}");
        assert_eq!(a.color, b.color, "color at {i}");
        assert_eq!(a.underline, b.underline, "underline at {i}");
        assert_eq!(a.script, b.script, "script at {i}");
    }
    let (p0, p1) = (back.para_style(0), back.para_style(1));
    assert_eq!(p0.align, None);
    assert_eq!(p1.align, Some(TextAlign::Right));
    assert_eq!(p1.indent_left, 12.0);
    assert_eq!(p1.space_before, 6.0);
    assert_eq!(back.transform, original.transform);
}

#[test]
fn the_pixels_from_the_file_are_kept_until_the_text_is_edited() {
    let doc = text_doc(rich());
    let before = words(&doc).pixel_bounds();
    let (bytes, _) = to_bytes(&doc).unwrap();
    let loaded = from_bytes(&bytes).unwrap();
    let after = words(&loaded.doc).pixel_bounds();
    assert_eq!(before, after);
}

#[test]
fn a_paragraph_box_keeps_its_width_and_baseline() {
    let mut s = rich();
    s.box_width = Some(180.0);
    let doc = text_doc(s.clone());
    let (bytes, _) = to_bytes(&doc).unwrap();
    let back = from_bytes(&bytes).unwrap();
    let back = text_of(&back.doc);
    assert_eq!(back.box_width, Some(180.0));
    assert!((back.transform[5] - s.transform[5]).abs() < 1e-6);
}

#[test]
fn wide_characters_keep_their_runs_aligned() {
    let mut s = TextSpec {
        text: "a\u{1F600}b cd".into(),
        family: "Outfit".into(),
        size: 20.0,
        transform: [1.0, 0.0, 0.0, 1.0, 10.0, 40.0],
        ..TextSpec::default()
    };
    s.style_range(
        3..5,
        &CharStyle {
            bold: Some(true),
            ..CharStyle::default()
        },
    );
    let doc = text_doc(s.clone());
    let (bytes, _) = to_bytes(&doc).unwrap();
    let back = from_bytes(&bytes).unwrap();
    let back = text_of(&back.doc);
    assert_eq!(back.text, s.text);
    assert_eq!(back.filled_at(2).bold, Some(false));
    assert_eq!(back.filled_at(3).bold, Some(true));
    assert_eq!(back.filled_at(4).bold, Some(true));
}

#[test]
fn warped_and_vertical_text_stays_text() {
    for style in WarpStyle::ALL {
        let mut s = rich();
        s.warp = Some(TextWarp {
            bend: -0.35,
            h_distort: 0.2,
            v_distort: -0.1,
            vertical: true,
            ..TextWarp::new(style)
        });
        let (bytes, warnings) = to_bytes(&text_doc(s.clone())).unwrap();
        assert!(
            !warnings.iter().any(|w| w.contains("pixels")),
            "{warnings:?}"
        );
        let back = from_bytes(&bytes).unwrap();
        assert_eq!(text_of(&back.doc).warp, s.warp);
    }
    let mut s = rich();
    s.vertical = true;
    s.box_width = None;
    let (bytes, _) = to_bytes(&text_doc(s)).unwrap();
    let back = from_bytes(&bytes).unwrap();
    assert!(text_of(&back.doc).vertical);
}

#[test]
fn text_on_a_path_is_saved_as_pixels_with_a_warning() {
    let mut s = rich();
    s.on_path = Some(TextPath {
        commands: vec![PathCmd::Move([0.0, 0.0]), PathCmd::Line([200.0, 0.0])],
        start: 0.0,
        flip: false,
        dynamic: None,
    });
    let (bytes, warnings) = to_bytes(&text_doc(s)).unwrap();
    let said = |w: &String| w.contains("on a path") && w.contains("saved as pixels");
    assert!(warnings.iter().any(said), "{warnings:?}");
    let back = from_bytes(&bytes).unwrap();
    assert!(matches!(words(&back.doc).props.kind, LayerKind::Raster));
}

#[test]
fn text_in_a_font_that_is_not_installed_keeps_its_look_and_its_words() {
    let mut s = rich();
    s.family = "No Such Typeface".into();
    s.runs.clear();
    let doc = text_doc(s);
    let (bytes, warnings) = to_bytes(&doc).unwrap();
    assert!(warnings.iter().any(|w| w.contains("not installed")));
    let back = from_bytes(&bytes).unwrap();
    let said = |w: &String| w.contains("NoSuchTypeface is not installed");
    assert!(back.warnings.iter().any(said), "{:?}", back.warnings);
    let (now, then) = (words(&back.doc), words(&doc));
    let LayerKind::Text(spec) = &now.props.kind else {
        panic!("not text");
    };
    assert_eq!(spec.family, "NoSuchTypeface");
    let area = then.own_box();
    assert!(now.own_box() == area && !area.is_empty());
    assert_eq!(now.pixels.read_rect(area), then.pixels.read_rect(area));
    // Turning it keeps the look too, and the name goes back into a PSD.
    let mut turned = back.doc.clone();
    let id = now.id;
    let half = Affine::rotate_about(std::f64::consts::PI, (200.0, 200.0));
    let mut fonts = FontLibrary::empty();
    transform_layer(&mut turned, id, half, Quality::Bicubic, &mut fonts);
    let box_now = turned.layer(id).unwrap().own_box();
    assert!((box_now.w - area.w).abs() <= 2 && (box_now.h - area.h).abs() <= 2);
    let again = from_bytes(&to_bytes(&turned).unwrap().0).unwrap();
    assert!(matches!(&words(&again.doc).props.kind,
        LayerKind::Text(s) if s.family == "NoSuchTypeface"));
}

/// Writes a PSD for `scripts/verify-samples.py`, which reads it back with
/// `psd-tools`. Does nothing unless `PHOTOGON_SAMPLE_DIR` names a folder.
#[test]
fn write_rich_text_for_other_programs() {
    let Some(dir) = std::env::var_os("PHOTOGON_SAMPLE_DIR") else {
        return;
    };
    let doc = text_doc(rich());
    let (bytes, warnings) = to_bytes(&doc).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let dir = std::path::Path::new(&dir);
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join("rich-text.psd"), bytes).unwrap();
}
