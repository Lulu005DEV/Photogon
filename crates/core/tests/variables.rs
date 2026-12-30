//! Variables and data sets: from a CSV file, onto text and visibility, into
//! files, and through the project file.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::sync::{Arc, Mutex};

use photogon_core::automate::{
    Bind, Fonts, apply_set, export_sets, import_table, parse_csv, set_text,
};
use photogon_core::doc::{Document, Layer, LayerKind, TextSpec};
use photogon_core::io::{self, ExportFormat, Options, project};
use photogon_core::{LayerId, Pixels};

fn fonts() -> Fonts {
    Arc::new(Mutex::new(common::fonts()))
}

/// A card with a text layer called "Name" and a badge layer.
fn card(fonts: &Fonts) -> (Document, LayerId, LayerId) {
    let mut doc = Document::new(300, 120, Some([255, 255, 255, 255]));
    let spec = TextSpec {
        text: "Name".into(),
        family: "Outfit".into(),
        size: 40.0,
        color: [0, 0, 0, 255],
        transform: [1.0, 0.0, 0.0, 1.0, 10.0, 20.0],
        ..TextSpec::default()
    };
    let id = doc.allocate_id();
    let mut layer = Layer::new(id, "Name", LayerKind::Text(Box::new(spec.clone())));
    layer.pixels = Pixels::from_u8(fonts.lock().unwrap().render(&spec), doc.depth);
    doc.insert_top(layer);
    let badge = doc.allocate_id();
    let mut layer = Layer::new(badge, "Badge", LayerKind::Raster);
    layer.write_canvas8(
        photogon_core::IRect::new(250, 0, 50, 50),
        &vec![[200, 0, 0, 255]; 2500],
    );
    doc.insert_top(layer);
    (doc, id, badge)
}

fn dark_pixels(doc: &Document) -> usize {
    photogon_core::composite::flatten(doc)
        .iter()
        .filter(|p| p[0] < 128 && p[1] < 128)
        .count()
}

fn with_variables(fonts: &Fonts) -> Document {
    let (mut doc, text, badge) = card(fonts);
    doc.extras
        .variables
        .define("name", Bind::Text, text)
        .unwrap();
    doc.extras
        .variables
        .define("vip", Bind::Visible, badge)
        .unwrap();
    let table =
        parse_csv("name,vip,extra\nAda Lovelace,yes,1\nBob,no,2\n\"Cy, Jr.\",maybe,3\n").unwrap();
    let notes = import_table(&mut doc.extras.variables, &table, true);
    assert!(notes.iter().any(|n| n.contains("extra")), "{notes:?}");
    doc
}

#[test]
fn variable_names_are_checked() {
    let fonts = fonts();
    let (mut doc, text, _) = card(&fonts);
    let v = &mut doc.extras.variables;
    assert!(v.define("", Bind::Text, text).is_err());
    assert!(v.define("a,b", Bind::Text, text).is_err());
    v.define("Title", Bind::Text, text).unwrap();
    assert!(v.define("title", Bind::Visible, text).is_err());
}

#[test]
fn a_table_becomes_data_sets() {
    let fonts = fonts();
    let doc = with_variables(&fonts);
    let sets = &doc.extras.variables.sets;
    assert_eq!(sets.len(), 3);
    assert_eq!(sets[0].name, "Ada Lovelace");
    assert_eq!(sets[2].values["name"], "Cy, Jr.");
    assert!(!sets[0].values.contains_key("extra"));
    let mut none = doc.extras.variables.clone();
    let stranger = parse_csv("other\n1\n").unwrap();
    let notes = import_table(&mut none, &stranger, false);
    assert!(
        notes.iter().any(|n| n.contains("matches no variable")),
        "{notes:?}"
    );
    assert_eq!(none.sets.len(), 3, "no column matched, nothing was added");
}

#[test]
fn applying_a_data_set_changes_the_text_and_the_badge() {
    let fonts = fonts();
    let mut doc = with_variables(&fonts);
    let before = dark_pixels(&doc);
    let sets = doc.extras.variables.sets.clone();
    assert!(apply_set(&mut doc, &sets[0], &fonts).is_empty());
    let LayerKind::Text(spec) = &doc
        .layers()
        .find(|l| l.props.name == "Name")
        .unwrap()
        .props
        .kind
    else {
        panic!("not text");
    };
    assert_eq!(spec.text, "Ada Lovelace");
    assert!(dark_pixels(&doc) > before, "a longer name draws more ink");
    let badge = |d: &Document| {
        d.layers()
            .find(|l| l.props.name == "Badge")
            .unwrap()
            .props
            .visible
    };
    assert!(badge(&doc));
    assert!(apply_set(&mut doc, &sets[1], &fonts).is_empty());
    assert!(!badge(&doc));
    // "maybe" is not a yes or a no: it is said, and the badge is left alone.
    let notes = apply_set(&mut doc, &sets[2], &fonts);
    assert!(notes.iter().any(|n| n.contains("maybe")), "{notes:?}");
    assert!(!badge(&doc));
}

#[test]
fn text_variables_refuse_layers_that_are_not_text() {
    let fonts = fonts();
    let (mut doc, _, badge) = card(&fonts);
    assert!(
        set_text(&mut doc, badge, "x", &fonts)
            .unwrap_err()
            .contains("not a text layer")
    );
}

#[test]
fn one_file_is_written_for_each_data_set() {
    let fonts = fonts();
    let doc = with_variables(&fonts);
    let dir = std::env::temp_dir().join(format!("photogon-vars-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let done = export_sets(
        &doc,
        &fonts,
        &dir,
        "card",
        ExportFormat::Png,
        Options::default(),
    )
    .unwrap();
    assert_eq!(done.files.len(), 3);
    for name in ["card_Ada Lovelace.png", "card_Bob.png", "card_Cy, Jr..png"] {
        assert!(dir.join(name).exists(), "{name}");
    }
    let ada = io::open(&dir.join("card_Ada Lovelace.png")).unwrap().doc;
    let bob = io::open(&dir.join("card_Bob.png")).unwrap().doc;
    assert!(dark_pixels(&ada) != dark_pixels(&bob));
    // The document itself was not touched.
    assert!(
        doc.layers()
            .any(|l| l.props.name == "Badge" && l.props.visible)
    );
    let empty = Document::new(4, 4, None);
    assert!(
        export_sets(
            &empty,
            &fonts,
            &dir,
            "x",
            ExportFormat::Png,
            Options::default()
        )
        .is_err()
    );
}

#[test]
fn variables_survive_a_project_file() {
    let fonts = fonts();
    let doc = with_variables(&fonts);
    let loaded = project::from_bytes(&project::to_bytes(&doc).unwrap())
        .unwrap()
        .doc;
    assert_eq!(loaded.extras.variables, doc.extras.variables);
    assert_eq!(loaded.extras.variables.bindings.len(), 2);
}
