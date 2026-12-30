//! Where Paste puts things, Paste Special and Copy Merged.

#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use common::{App, choose, drag, pixel, run_command, settle, with_document};
use egui::{Color32, ColorImage, Key, Modifiers, pos2};
use photogon::commands::Command;
use photogon::tools::Tool;
use photogon_core::{Document, IRect};

fn doc(h: &App) -> &Document {
    &h.state().tab().unwrap().doc
}

fn active_bounds(h: &App) -> IRect {
    doc(h).active_layer().unwrap().pixel_bounds()
}

/// An 800 x 600 picture with a 200 x 200 square selected at (450, 120) and copied.
fn copied_square() -> App {
    let mut h = with_document(800, 600);
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (450.0, 120.0), (650.0, 320.0));
    assert_eq!(
        photogon_core::select::bounds(doc(&h)),
        Some(IRect::new(450, 120, 200, 200))
    );
    h.key_press_modifiers(Modifiers::COMMAND, Key::C);
    settle(&mut h);
    h
}

#[test]
fn paste_into_a_smaller_picture_lands_in_the_middle() {
    let mut h = copied_square();
    h.state_mut()
        .new_untitled(Document::new(400, 300, Some([255; 4])));
    settle(&mut h);
    h.key_press_modifiers(Modifiers::COMMAND, Key::V);
    settle(&mut h);
    assert_eq!(doc(&h).rows().len(), 2);
    assert_eq!(active_bounds(&h), IRect::new(100, 50, 200, 200));
}

#[test]
fn paste_in_place_keeps_the_copied_position() {
    let mut h = copied_square();
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::V);
    settle(&mut h);
    assert_eq!(active_bounds(&h), IRect::new(450, 120, 200, 200));
    assert_eq!(
        h.state().tab().unwrap().history.labels().last(),
        Some("Paste in Place")
    );
}

#[test]
fn paste_goes_to_the_middle_of_the_selection() {
    let mut h = copied_square();
    drag(&mut h, (0.0, 0.0), (100.0, 100.0));
    h.key_press_modifiers(Modifiers::COMMAND, Key::V);
    settle(&mut h);
    assert_eq!(active_bounds(&h), IRect::new(-50, -50, 200, 200));
}

#[test]
fn paste_goes_to_the_middle_of_what_is_on_screen() {
    let mut h = copied_square();
    run_command(&mut h, Command::Deselect);
    {
        let tab = h.state_mut().tab_mut().unwrap();
        tab.view.zoom = 8.0;
        tab.view.center = pos2(200.0, 400.0);
    }
    h.step();
    h.key_press_modifiers(Modifiers::COMMAND, Key::V);
    settle(&mut h);
    let b = active_bounds(&h);
    let middle = (b.x + b.w / 2, b.y + b.h / 2);
    assert!(
        (middle.0 - 200).abs() <= 1 && (middle.1 - 400).abs() <= 1,
        "{b:?}"
    );
}

#[test]
fn paste_into_and_outside_mask_the_new_layer() {
    let mut h = copied_square();
    drag(&mut h, (100.0, 100.0), (300.0, 300.0));
    run_command(&mut h, Command::PasteInto);
    let layer = doc(&h).active_layer().unwrap();
    let mask = layer.mask.as_ref().unwrap();
    assert_eq!((mask.get(200, 200), mask.get(50, 50)), (255, 0));
    assert!(layer.props.mask_unlinked);
    assert_eq!(layer.pixel_bounds(), IRect::new(100, 100, 200, 200));
    drag(&mut h, (100.0, 100.0), (300.0, 300.0));
    run_command(&mut h, Command::PasteOutside);
    let mask = doc(&h).active_layer().unwrap().mask.clone().unwrap();
    assert_eq!((mask.get(200, 200), mask.get(50, 50)), (0, 255));
}

#[test]
fn paste_into_needs_a_selection() {
    let mut h = copied_square();
    run_command(&mut h, Command::Deselect);
    assert!(!Command::PasteInto.enabled(h.state()));
    assert!(Command::PasteInPlace.enabled(h.state()));
}

#[test]
fn copy_merged_copies_what_you_see() {
    let mut h = with_document(800, 600);
    run_command(&mut h, Command::NewLayer);
    h.state_mut().foreground = [255, 0, 0, 255];
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (300.0, 300.0), (400.0, 400.0));
    run_command(&mut h, Command::FillForeground);
    // A new selection over red on the new layer and white below it.
    run_command(&mut h, Command::Deselect);
    drag(&mut h, (350.0, 300.0), (450.0, 400.0));
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::C);
    settle(&mut h);
    run_command(&mut h, Command::PasteInPlace);
    let layer = doc(&h).active_layer().unwrap();
    assert_eq!(layer.pixel_bounds(), IRect::new(350, 300, 100, 100));
    assert_eq!(layer.pixel8(360, 350), [255, 0, 0, 255]);
    assert_eq!(layer.pixel8(440, 350), [255, 255, 255, 255]);
}

#[test]
fn the_menu_pastes_a_picture_copied_in_another_program() {
    let mut h = with_document(800, 600);
    h.state_mut().clipboard_reader = || {
        Some(ColorImage::new(
            [40, 20],
            vec![Color32::from_rgb(0, 0, 255); 800],
        ))
    };
    assert!(Command::Paste.enabled(h.state()));
    run_command(&mut h, Command::Paste);
    assert_eq!(active_bounds(&h), IRect::new(380, 290, 40, 20));
    assert_eq!(pixel(&h, 400, 300), [0, 0, 255, 255]);
}

#[test]
fn with_nothing_to_paste_the_status_bar_says_so() {
    let mut h = with_document(200, 200);
    run_command(&mut h, Command::Paste);
    assert_eq!(doc(&h).rows().len(), 1);
    assert!(h.state().status.contains("nothing to paste"));
}
