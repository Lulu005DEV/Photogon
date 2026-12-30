//! 0.3 Phase 15: the Frame tool, its two parts, and pictures in frames.

#![allow(clippy::unwrap_used)]

mod common;

use common::dropping::drop_file;
use common::layer_rows::rect;
use common::mouse::{click_with, double_click};
use common::picker::FixedPicker;
use common::{App, choose, drag, pixel, run_command, screen, settle, temp_path, with_document};
use egui::{Key, Modifiers};
use photogon::commands::Command as C;
use photogon::tools::Tool;
use photogon_core::doc::FramePart;
use photogon_core::{Document, IRect, Layer, LayerId, LayerKind};

const WHITE: [u8; 4] = [255; 4];

fn doc(h: &App) -> &Document {
    &h.state().tab().unwrap().doc
}

fn active(h: &App) -> &Layer {
    doc(h).active_layer().unwrap()
}

fn part(h: &App, id: LayerId) -> FramePart {
    h.state().tab().unwrap().frame_part(id)
}

/// A 200 x 100 picture, red on the left and blue on the right, as a file.
fn picture(name: &str) -> std::path::PathBuf {
    let mut doc = Document::empty(200, 100);
    let mut layer = Layer::raster(doc.allocate_id(), "Picture");
    for (x, y) in (0..200).flat_map(|x| (0..100).map(move |y| (x, y))) {
        let c = if x < 100 {
            [255, 0, 0, 255]
        } else {
            [0, 0, 255, 255]
        };
        layer.pixels.set8(x, y, c);
    }
    doc.insert_top(layer);
    let path = temp_path(name);
    std::fs::write(&path, photogon_core::io::project::to_bytes(&doc).unwrap()).unwrap();
    path
}

/// A white 300 x 200 page with a frame at 50, 50 of 100 x 100, filled.
fn framed(name: &str) -> (App, LayerId) {
    let mut h = with_document(300, 200);
    // An empty layer: the frame is not drawn round the page.
    run_command(&mut h, C::NewLayer);
    h.key_press(Key::K);
    settle(&mut h);
    assert_eq!(h.state().tools.current, Tool::Frame);
    drag(&mut h, (50.0, 50.0), (150.0, 150.0));
    let id = active(&h).id;
    assert!(doc(&h).is_empty_frame(id));
    h.state_mut().picker = Box::new(FixedPicker(picture(name)));
    run_command(&mut h, C::PlaceFile);
    settle(&mut h);
    (h, id)
}

#[test]
fn a_picture_placed_into_a_frame_fills_it() {
    let (h, id) = framed("frame-a.photogon");
    assert!(h.state().transform.is_none(), "nothing to confirm");
    assert_eq!(doc(&h).active, Some(id));
    assert_eq!(active(&h).props.name, "frame-a Frame");
    assert_eq!(active(&h).pixel_bounds(), IRect::new(50, 50, 100, 100));
    assert_eq!(pixel(&h, 60, 100), [255, 0, 0, 255]);
    assert_eq!(pixel(&h, 140, 100), [0, 0, 255, 255]);
    assert_eq!(pixel(&h, 40, 100), WHITE);
}

#[test]
fn the_picture_and_the_frame_move_apart_and_together() {
    let (mut h, id) = framed("frame-b.photogon");
    choose(&mut h, Tool::Move);
    // Inside: the picture, whose middle is where the colours meet.
    drag(&mut h, (100.0, 100.0), (130.0, 100.0));
    assert_eq!(part(&h, id), FramePart::Content);
    assert_eq!(active(&h).pixel_bounds(), IRect::new(50, 50, 100, 100));
    assert_eq!(pixel(&h, 120, 100), [255, 0, 0, 255], "moved to the right");
    // The border: the frame.
    drag(&mut h, (50.0, 100.0), (70.0, 100.0));
    assert_eq!(part(&h, id), FramePart::Frame);
    assert_eq!(active(&h).pixel_bounds(), IRect::new(70, 50, 100, 100));
    assert_eq!(pixel(&h, 120, 100), [255, 0, 0, 255], "the picture stayed");
    // Double-click: both.
    let at = screen(&h, 120.0, 100.0);
    double_click(&mut h, at);
    settle(&mut h);
    assert_eq!(part(&h, id), FramePart::Both);
    drag(&mut h, (120.0, 100.0), (120.0, 80.0));
    assert_eq!(active(&h).pixel_bounds(), IRect::new(70, 30, 100, 100));
    run_command(&mut h, C::Undo);
    run_command(&mut h, C::Undo);
    run_command(&mut h, C::Undo);
    assert_eq!(active(&h).pixel_bounds(), IRect::new(50, 50, 100, 100));
    assert_eq!(pixel(&h, 110, 100), [0, 0, 255, 255]);
}

#[test]
fn the_frame_is_pulled_by_its_handles_and_the_picture_stays() {
    let (mut h, _) = framed("frame-c.photogon");
    drag(&mut h, (150.0, 150.0), (190.0, 150.0));
    assert_eq!(active(&h).pixel_bounds(), IRect::new(50, 50, 140, 100));
    assert_eq!(pixel(&h, 180, 100), [0, 0, 255, 255]);
    // Free Transform on the outline alone does the same by number.
    let id = active(&h).id;
    h.state_mut()
        .tab_mut()
        .unwrap()
        .pick_part(id, FramePart::Content);
    photogon::transforming::begin(h.state_mut());
    settle(&mut h);
    let session = h.state().transform.as_ref().unwrap();
    assert_eq!(
        session.size(),
        egui::vec2(200.0, 100.0),
        "all of the picture"
    );
    h.key_press(Key::Escape);
    settle(&mut h);
}

#[test]
fn the_two_pictures_in_the_panel_pick_the_parts() {
    let (mut h, id) = framed("frame-d.photogon");
    let name = active(&h).props.name.clone();
    let frame = rect(&h, &format!("Frame of {name}")).center();
    click_with(&mut h, frame, Modifiers::NONE);
    assert_eq!(part(&h, id), FramePart::Frame);
    let inside = rect(&h, &format!("Contents of {name}")).center();
    click_with(&mut h, inside, Modifiers::NONE);
    assert_eq!(part(&h, id), FramePart::Content);
    click_with(&mut h, frame, Modifiers::SHIFT);
    assert_eq!(part(&h, id), FramePart::Both);
}

#[test]
fn a_frame_drawn_over_a_layer_goes_round_it() {
    let mut h = with_document(200, 200);
    run_command(&mut h, C::NewLayer);
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (20.0, 20.0), (120.0, 120.0));
    run_command(&mut h, C::FillForeground);
    run_command(&mut h, C::Deselect);
    choose(&mut h, Tool::Frame);
    h.state_mut().tools.options.frame_round = true;
    drag(&mut h, (40.0, 40.0), (100.0, 100.0));
    assert!(active(&h).frame().is_some());
    assert_eq!(doc(&h).rows().len(), 2, "no new layer");
    assert_eq!(pixel(&h, 70, 70), [0, 0, 0, 255]);
    assert_eq!(pixel(&h, 42, 42), WHITE, "outside the ellipse");
    // Taken off again, all of the picture is there.
    run_command(&mut h, C::RemoveFrame);
    assert_eq!(pixel(&h, 25, 25), [0, 0, 0, 255]);
}

#[test]
fn a_shape_becomes_an_empty_frame_that_is_saved() {
    let mut h = with_document(200, 200);
    choose(&mut h, Tool::Ellipse);
    drag(&mut h, (50.0, 50.0), (150.0, 150.0));
    assert!(C::ConvertToFrame.enabled(h.state()));
    run_command(&mut h, C::ConvertToFrame);
    let id = active(&h).id;
    assert!(doc(&h).is_empty_frame(id));
    assert_eq!(pixel(&h, 100, 100), WHITE, "an empty frame prints nothing");
    let bytes = photogon_core::io::project::to_bytes(doc(&h)).unwrap();
    let back = photogon_core::io::project::from_bytes(&bytes).unwrap().doc;
    assert!(back.is_empty_frame(id), "saved");
    assert!(matches!(active(&h).props.kind, LayerKind::Smart(_)));
}

#[test]
fn a_file_dropped_on_a_frame_goes_into_it() {
    let mut h = with_document(300, 200);
    run_command(&mut h, C::NewLayer);
    h.key_press(Key::K);
    settle(&mut h);
    drag(&mut h, (50.0, 50.0), (150.0, 150.0));
    let id = active(&h).id;
    let path = picture("frame-drop.photogon");
    let over = screen(&h, 100.0, 100.0);
    h.event(egui::Event::PointerMoved(over));
    settle(&mut h);
    drop_file(&mut h, path);
    h.step();
    settle(&mut h);
    assert_eq!(h.state().tabs.len(), 1, "it is not opened beside it");
    assert!(!doc(&h).is_empty_frame(id));
    assert_eq!(pixel(&h, 60, 100), [255, 0, 0, 255]);
}
