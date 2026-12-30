//! Variables and data sets through the window.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, FixedPicker, frames, pixel, run_command, settle, temp_path, with_document};
use egui_kittest::kittest::{NodeT, Queryable};
use photogon::commands::Command;
use photogon_core::doc::{Bind, Layer, LayerKind, TextSpec};
use photogon_core::{Document, LayerId, Pixels};

/// A card with a text layer "Name" and a badge, variables defined for both.
fn card(h: &mut App) -> (LayerId, LayerId) {
    let mut doc = Document::new(300, 120, Some([255; 4]));
    let spec = TextSpec {
        text: "Name".into(),
        family: "Outfit".into(),
        size: 40.0,
        color: [0, 0, 0, 255],
        transform: [1.0, 0.0, 0.0, 1.0, 10.0, 20.0],
        ..TextSpec::default()
    };
    let text = doc.allocate_id();
    let mut layer = Layer::new(text, "Name", LayerKind::Text(Box::new(spec.clone())));
    layer.pixels = Pixels::from_u8(h.state().fonts.library().render(&spec), doc.depth);
    doc.insert_top(layer);
    let badge = doc.allocate_id();
    let mut layer = Layer::new(badge, "Badge", LayerKind::Raster);
    layer.write_canvas8(
        photogon_core::IRect::new(250, 0, 50, 50),
        &vec![[200, 0, 0, 255]; 2500],
    );
    doc.insert_top(layer);
    doc.extras
        .variables
        .define("name", Bind::Text, text)
        .unwrap();
    doc.extras
        .variables
        .define("vip", Bind::Visible, badge)
        .unwrap();
    h.state_mut().new_untitled(doc);
    settle(h);
    (text, badge)
}

#[test]
fn data_sets_load_from_csv_apply_and_undo() {
    let mut h = with_document(10, 10);
    let (_, _) = card(&mut h);
    run_command(&mut h, Command::DefineVariables);
    frames(&mut h);
    let csv = temp_path("people.csv");
    std::fs::write(&csv, "name,vip\nAda Lovelace,yes\nBob,no\n").unwrap();
    h.state_mut().picker = Box::new(FixedPicker(csv));
    h.get_by_label("Load CSV…").click();
    frames(&mut h);
    assert_eq!(h.state().tab().unwrap().doc.extras.variables.sets.len(), 2);
    h.get_by_label("2. Bob").click();
    frames(&mut h);
    let steps = h.state().tab().unwrap().history.applied();
    h.get_by_label("Apply Data Set").click();
    frames(&mut h);
    settle(&mut h);
    let doc = &h.state().tab().unwrap().doc;
    let name = doc.layers().find(|l| l.props.name == "Name").unwrap();
    let LayerKind::Text(spec) = &name.props.kind else {
        panic!("not text");
    };
    assert_eq!(spec.text, "Bob");
    assert!(
        !doc.layers()
            .find(|l| l.props.name == "Badge")
            .unwrap()
            .props
            .visible
    );
    assert_eq!(h.state().tab().unwrap().history.applied(), steps + 1);
    assert_eq!(pixel(&h, 275, 20), [255; 4], "the badge is hidden");
}

#[test]
fn a_file_is_written_for_each_data_set() {
    let mut h = with_document(10, 10);
    card(&mut h);
    let tab = h.state_mut().tab_mut().unwrap();
    tab.doc.extras.variables.sets = vec![
        photogon_core::doc::DataSet {
            name: "Ada".into(),
            values: [("name".to_owned(), "Ada".to_owned())].into(),
        },
        photogon_core::doc::DataSet {
            name: "Bob".into(),
            values: [("name".to_owned(), "Bob".to_owned())].into(),
        },
    ];
    run_command(&mut h, Command::DefineVariables);
    frames(&mut h);
    let dir = temp_path("cards");
    std::fs::create_dir_all(&dir).unwrap();
    h.state_mut().picker = Box::new(FixedPicker(dir.join("card.png")));
    h.get_by_label("Export a File for Each Data Set…").click();
    frames(&mut h);
    settle(&mut h);
    assert!(dir.join("card_Ada.png").exists() && dir.join("card_Bob.png").exists());
    assert!(
        h.state().status.contains("Wrote 2 file(s)"),
        "{}",
        h.state().status
    );
}

#[test]
fn a_table_with_no_matching_column_says_so() {
    let mut h = with_document(10, 10);
    card(&mut h);
    run_command(&mut h, Command::DefineVariables);
    frames(&mut h);
    let csv = temp_path("strangers.csv");
    std::fs::write(&csv, "other\n1\n").unwrap();
    h.state_mut().picker = Box::new(FixedPicker(csv));
    h.get_by_label("Load CSV…").click();
    frames(&mut h);
    assert!(
        h.state()
            .tab()
            .unwrap()
            .doc
            .extras
            .variables
            .sets
            .is_empty()
    );
    h.get_by_label_contains("No column matches a variable");
}

#[test]
fn a_variable_is_defined_and_removed_through_the_window() {
    let mut h = with_document(10, 10);
    let (text, _) = card(&mut h);
    h.state_mut().tab_mut().unwrap().doc.extras.variables = Default::default();
    run_command(&mut h, Command::DefineVariables);
    frames(&mut h);
    // The name box is the only unlabelled text input (the others are the
    // layer search and the colour box in the docks).
    let name_box = h
        .get_all_by_role(egui::Role::TextInput)
        .find(|n| n.accesskit_node().label().is_none())
        .unwrap();
    name_box.click();
    h.step();
    h.get_all_by_role(egui::Role::TextInput)
        .find(|n| n.accesskit_node().label().is_none())
        .unwrap()
        .type_text("title");
    frames(&mut h);
    // The layer chooser has no label of its own, only its chosen text.
    let (badges, names) = (
        h.get_all_by_label("Badge").count(),
        h.get_all_by_label("Name").count(),
    );
    // The Move tool's Auto-Select says "Layer" too; the window comes last.
    h.get_all_by_role(egui::Role::ComboBox)
        .rfind(|n| n.accesskit_node().value().as_deref() == Some("Layer"))
        .unwrap()
        .click();
    frames(&mut h);
    // Only text layers are offered for text replacement.
    assert_eq!(h.get_all_by_label("Badge").count(), badges);
    assert_eq!(h.get_all_by_label("Name").count(), names + 1);
    h.get_all_by_label("Name").last().unwrap().click();
    frames(&mut h);
    h.get_by_label("Add Variable").click();
    frames(&mut h);
    let vars = &h.state().tab().unwrap().doc.extras.variables;
    assert_eq!(vars.bindings.len(), 1);
    assert_eq!(vars.bindings[0].name, "title");
    assert_eq!(vars.bindings[0].layer, text);
    h.get_by_label_contains("title: Text replacement of");
    h.get_by_label("Remove").click();
    frames(&mut h);
    assert!(
        h.state()
            .tab()
            .unwrap()
            .doc
            .extras
            .variables
            .bindings
            .is_empty()
    );
    // Both changes were undo steps.
    let labels: Vec<&str> = h.state().tab().unwrap().history.labels().collect();
    assert!(labels.contains(&"Define Variable") && labels.contains(&"Remove Variable"));
}
