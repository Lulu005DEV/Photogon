//! Locks, colour labels and links in PSD and project files.

#![allow(clippy::unwrap_used)]

use photogon_core::color::WHITE;
use photogon_core::doc::{Light, Locks, Shadow};
use photogon_core::io::{project, psd};
use photogon_core::{Document, IRect, Layer, LayerId};

fn marked() -> (Document, LayerId, LayerId) {
    let mut doc = Document::new(64, 64, Some(WHITE));
    let rect = IRect::new(4, 4, 10, 10);
    let mut a = Layer::raster(doc.allocate_id(), "Alpha");
    a.write_canvas8(rect, &vec![[255, 0, 0, 255]; rect.area()]);
    a.props.locks = Locks {
        transparency: true,
        pixels: false,
        position: true,
    };
    a.props.label = 4;
    let a = doc.insert_top(a);
    let mut b = Layer::raster(doc.allocate_id(), "Beta");
    b.write_canvas8(rect, &vec![[0, 0, 255, 255]; rect.area()]);
    b.props.locks.pixels = true;
    b.props.label = 6;
    let b = doc.insert_top(b);
    (doc, a, b)
}

fn named<'a>(doc: &'a Document, name: &str) -> &'a Layer {
    doc.layers().find(|l| l.props.name == name).unwrap()
}

#[test]
fn locks_and_labels_survive_a_psd_round_trip() {
    let (doc, _, _) = marked();
    let (bytes, warnings) = psd::to_bytes(&doc).unwrap();
    assert!(
        !warnings.iter().any(|w| w.to_lowercase().contains("lock")),
        "{warnings:?}"
    );
    let back = psd::from_bytes(&bytes).unwrap();
    let a = named(&back.doc, "Alpha");
    assert_eq!(
        a.props.locks,
        Locks {
            transparency: true,
            pixels: false,
            position: true
        }
    );
    assert_eq!(a.props.label, 4);
    let b = named(&back.doc, "Beta");
    assert!(b.props.locks.pixels && !b.props.locks.position);
    assert_eq!(b.props.label, 6);
}

#[test]
fn linked_layers_stay_linked() {
    let (mut doc, a, b) = marked();
    assert!(doc.link_layers(&[a, b]));
    let (bytes, warnings) = psd::to_bytes(&doc).unwrap();
    assert!(!warnings.iter().any(|w| w.contains("link")), "{warnings:?}");
    let back = psd::from_bytes(&bytes).unwrap();
    let link = |name| named(&back.doc, name).props.link;
    assert!(link("Alpha") != 0 && link("Alpha") == link("Beta"));
}

#[test]
fn a_document_without_links_gives_no_link_warning() {
    let (doc, _, _) = marked();
    let (_, warnings) = psd::to_bytes(&doc).unwrap();
    assert!(
        !warnings.iter().any(|w| w.contains("links")),
        "{warnings:?}"
    );
}

#[test]
fn project_files_keep_locks_labels_and_links() {
    let (mut doc, a, b) = marked();
    assert!(doc.link_layers(&[a, b]));
    let back = project::from_bytes(&project::to_bytes(&doc).unwrap()).unwrap();
    assert!(back.warnings.is_empty(), "{:?}", back.warnings);
    let (x, y) = (named(&back.doc, "Alpha"), named(&back.doc, "Beta"));
    assert_eq!(x.props.locks, named(&doc, "Alpha").props.locks);
    assert_eq!(y.props.label, 6);
    assert_ne!(x.props.link, 0);
    assert_eq!(x.props.link, y.props.link);
}

#[test]
fn notes_and_artboards_stay() {
    let mut d = Document::empty(300, 200);
    d.add_artboard(IRect::new(0, 0, 100, 100), Some([255; 4]));
    let at = d.extras.marks.add_note((30, 40));
    let note = d.extras.marks.notes.iter_mut().find(|n| n.id == at);
    note.unwrap().text = "Grün\nor blue?".into();
    let back = psd::from_bytes(&psd::to_bytes(&d).unwrap().0).unwrap().doc;
    assert_eq!(back.artboards().len(), 1);
    let note = &back.extras.marks.notes[0];
    assert_eq!((note.at, note.text.as_str()), ((30, 40), "Grün\nor blue?"));
}

#[test]
fn the_shared_light_and_a_style_on_a_group_survive() {
    let (mut doc, id, _) = marked();
    let group = doc.group_layer(id).unwrap();
    let shadow = Shadow {
        global_light: true,
        ..Shadow::default()
    };
    doc.layer_mut(group).unwrap().props.effects.drop_shadow = vec![shadow.clone()];
    doc.extras.light = Light {
        angle: 75.0,
        altitude: 55.0,
    };
    let (bytes, warnings) = psd::to_bytes(&doc).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let back = psd::from_bytes(&bytes).unwrap();
    assert!(back.warnings.is_empty(), "{:?}", back.warnings);
    assert_eq!(back.doc.extras.light, doc.extras.light);
    let group = back.doc.layers().find(|l| l.is_group()).unwrap();
    assert!(group.props.effects.drop_shadow[0].global_light);
}
