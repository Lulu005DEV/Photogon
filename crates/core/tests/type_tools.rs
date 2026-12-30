//! Spell check, find and replace and glyph lists.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use photogon_core::doc::{CharStyle, Document, LayerKind, TextSpec};
use photogon_core::text::BLOCKS;
use photogon_core::text::search::{Options, find, find_in, replace_all};
use photogon_core::text::spell::Speller;

fn doc_with(texts: &[&str]) -> Document {
    let mut doc = Document::new(200, 100, Some([255; 4]));
    for t in texts {
        let id = doc.allocate_id();
        let layer = photogon_core::Layer::new(
            id,
            "text",
            LayerKind::Text(Box::new(TextSpec {
                text: (*t).into(),
                ..TextSpec::default()
            })),
        );
        doc.insert_top(layer);
    }
    doc
}

#[test]
fn the_dictionary_knows_words_and_flags_typos() {
    let s = Speller::english().expect("the bundled dictionary loads");
    assert!(s.is_ok("photograph"));
    assert!(s.is_ok("Photographs"));
    assert!(s.is_ok("don't"));
    assert!(s.is_ok("don\u{2019}t"), "a curly apostrophe is fine");
    assert!(!s.is_ok("photograff"));
    let fixes = s.suggest("photograff");
    assert!(fixes.iter().any(|w| w == "photograph"), "{fixes:?}");
}

#[test]
fn mistakes_give_character_ranges_and_skip_acronyms_and_numbers() {
    let s = Speller::english().unwrap();
    let text = "A quick brwn fox, NASA 42 and abc123, \u{201c}fine\u{201d}.";
    let found: Vec<String> = s
        .mistakes(text)
        .into_iter()
        .map(|r| text.chars().skip(r.start).take(r.len()).collect())
        .collect();
    assert_eq!(found, vec!["brwn"], "only the real typo: {found:?}");
}

#[test]
fn ignoring_and_adding_words_stops_them_being_flagged() {
    let mut s = Speller::english().unwrap();
    assert!(!s.is_ok("photogon"));
    s.ignore("Photogon");
    assert!(s.is_ok("photogon"));
    assert!(!s.is_ok("zzyzx"));
    s.add("zzyzx");
    assert!(s.is_ok("zzyzx"));
}

#[test]
fn finding_counts_characters_and_honours_the_options() {
    let o = Options::default();
    assert_eq!(find_in("Cat cat concat", "cat", o).len(), 3);
    let case = Options {
        match_case: true,
        ..o
    };
    assert_eq!(find_in("Cat cat concat", "cat", case).len(), 2);
    let whole = Options {
        whole_word: true,
        ..o
    };
    assert_eq!(find_in("Cat cat concat", "cat", whole), vec![0..3, 4..7]);
    assert_eq!(find_in("na\u{ef}ve na\u{ef}ve", "ve", o), vec![3..5, 9..11]);
    assert!(find_in("abc", "", o).is_empty());
}

#[test]
fn replace_all_changes_every_text_layer_and_keeps_styles() {
    let mut lib = common::fonts();
    let mut doc = doc_with(&["red and red", "none here", "Red"]);
    // Style the first "red" of the first layer.
    let first = doc.layers().next().map(|l| l.id).unwrap();
    let id = doc
        .layers()
        .find(|l| matches!(&l.props.kind, LayerKind::Text(s) if s.text == "red and red"))
        .unwrap()
        .id;
    let _ = first;
    if let LayerKind::Text(spec) = &mut doc.layer_mut(id).unwrap().props.kind {
        spec.style_range(
            8..11,
            &CharStyle {
                bold: Some(true),
                ..CharStyle::default()
            },
        );
    }
    assert_eq!(find(&doc, "red", Options::default()).len(), 3);
    let n = replace_all(&mut doc, "red", "green", Options::default(), &mut lib);
    assert_eq!(n, 3);
    let LayerKind::Text(spec) = &doc.layer(id).unwrap().props.kind else {
        panic!("text layer");
    };
    assert_eq!(spec.text, "green and green");
    assert_eq!(spec.filled_at(0).bold, Some(false));
    assert_eq!(spec.filled_at(10).bold, Some(true), "the style moved along");
    assert!(
        doc.layer(id).unwrap().pixel_bounds().w > 0,
        "the pixels were redrawn"
    );
}

#[test]
fn a_font_lists_the_characters_it_has() {
    let mut lib = common::fonts();
    let covered = lib.covered("Outfit");
    assert!(covered.contains(&'A') && covered.contains(&'z'));
    assert!(!covered.contains(&'\u{1F600}'), "no emoji in Outfit");
    let latin = BLOCKS[0].pick(&covered);
    assert!(latin.len() > 60, "{} basic Latin glyphs", latin.len());
    assert!(lib.covered("No Such Family").is_empty());
}

#[test]
fn a_font_sample_is_cropped_to_the_ink() {
    let mut lib = common::fonts();
    let s = lib
        .sample("Outfit", "Hello", 24.0, [0, 0, 0, 255])
        .expect("something is drawn");
    assert!(s.width > 30 && s.width < 120, "{}", s.width);
    assert!(s.height > 10 && s.height < 40, "{}", s.height);
    assert_eq!(s.rgba.len(), s.width * s.height * 4);
    assert!(s.rgba.chunks(4).any(|p| p[3] == 255 || p[3] > 128));
    assert!(lib.sample("Outfit", "   ", 24.0, [0, 0, 0, 255]).is_none());
}
