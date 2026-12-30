//! 0.2 Phase 1: locks are honoured by commands and editors, not only by painting.

#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use common::{App, run_command, with_document};
use photogon::commands::Command;
use photogon_core::doc::{LayerKind, Locks, TextSpec};
use photogon_core::{IRect, Layer};

fn lock(h: &mut App, locks: Locks) {
    let tab = h.state_mut().tab_mut().unwrap();
    let id = tab.doc.active.unwrap();
    tab.doc.layer_mut(id).unwrap().props.locks = locks;
}

const POSITION: Locks = Locks {
    transparency: false,
    pixels: false,
    position: true,
};
const PIXELS: Locks = Locks {
    transparency: false,
    pixels: true,
    position: false,
};

fn add_content(h: &mut App) {
    let tab = h.state_mut().tab_mut().unwrap();
    let rect = IRect::new(10, 10, 20, 20);
    let id = tab.doc.active.unwrap();
    tab.doc
        .layer_mut(id)
        .unwrap()
        .write_canvas8(rect, &vec![[9, 9, 9, 255]; rect.area()]);
}

#[test]
fn a_position_locked_layer_cannot_be_transformed_flipped_or_rotated() {
    let mut h = with_document(100, 100);
    assert!(Command::FreeTransform.enabled(h.state()));
    assert!(Command::LayerFlipHorizontal.enabled(h.state()));
    lock(&mut h, POSITION);
    for command in [
        Command::FreeTransform,
        Command::LayerClockwise,
        Command::LayerCounterClockwise,
        Command::LayerHalfTurn,
        Command::LayerFlipHorizontal,
        Command::LayerFlipVertical,
    ] {
        assert!(
            !command.enabled(h.state()),
            "{} should be unavailable",
            command.label()
        );
    }
    lock(&mut h, Locks::default());
    assert!(Command::FreeTransform.enabled(h.state()));
}

#[test]
fn a_pixel_locked_layer_cannot_have_its_mask_applied() {
    let mut h = with_document(100, 100);
    add_content(&mut h);
    run_command(&mut h, Command::MaskRevealAll);
    assert!(Command::MaskApply.enabled(h.state()));
    lock(&mut h, PIXELS);
    assert!(!Command::MaskApply.enabled(h.state()));
}

#[test]
fn a_pixel_locked_text_layer_ignores_edits() {
    let mut h = with_document(200, 100);
    let text = TextSpec {
        text: "Hi".into(),
        ..TextSpec::default()
    };
    {
        let tab = h.state_mut().tab_mut().unwrap();
        let id = tab.doc.allocate_id();
        let layer = Layer::new(id, "Words", LayerKind::Text(Box::new(text)));
        tab.doc.insert_above_active(layer);
    }
    lock(&mut h, PIXELS);
    let id = h.state().tab().unwrap().doc.active.unwrap();
    photogon::tools::update_text(h.state_mut(), id, |spec| spec.text = "Changed".into());
    let layer = h.state().tab().unwrap().doc.layer(id).unwrap();
    let LayerKind::Text(spec) = &layer.props.kind else {
        panic!("still a text layer");
    };
    assert_eq!(spec.text, "Hi", "the locked layer was not edited");
}
