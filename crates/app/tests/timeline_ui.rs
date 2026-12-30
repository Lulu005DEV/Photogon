//! The Timeline panel: making frames, changing them, playing them, and
//! writing them as an animated file.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, FixedPicker, frames, pixel, settle, temp_path, with_document};
use egui_kittest::kittest::{NodeT, Queryable};
use photogon::dialogs::{Dialog, ExportSettings};
use photogon::settings::ExportKind;
use photogon::workspace::layout::PanelId;
use photogon_core::doc::{Document, Layer, LayerId};
use photogon_core::{IRect, io};

const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

/// A document of three solid layers, only the lowest shown, and the panel
/// open in a window of its own so that all of it is on screen.
fn with_panel() -> (App, Vec<LayerId>) {
    let mut h = with_document(60, 40);
    let mut doc = Document::empty(60, 40);
    let mut ids = Vec::new();
    for (i, colour) in [RED, GREEN, BLUE].iter().enumerate() {
        let id = doc.allocate_id();
        let mut layer = Layer::raster(id, format!("Color {}", i + 1));
        layer.write_canvas8(IRect::new(0, 0, 60, 40), &vec![*colour; 2400]);
        layer.props.visible = i == 0;
        doc.insert_top(layer);
        ids.push(id);
    }
    h.state_mut().new_untitled(doc);
    common::float_panel(&mut h, PanelId::Timeline, [360.0, 700.0]);
    settle(&mut h);
    frames(&mut h);
    (h, ids)
}

fn click(h: &mut App, label: &str) {
    h.get_by_label(label).click();
    frames(h);
    settle(h);
}

fn timeline(h: &App) -> &photogon_core::doc::Timeline {
    &h.state().tab().unwrap().doc.extras.timeline
}

fn shown(h: &App, ids: &[LayerId]) -> Vec<bool> {
    let doc = &h.state().tab().unwrap().doc;
    ids.iter()
        .map(|i| doc.layer(*i).unwrap().props.visible)
        .collect()
}

#[test]
fn a_frame_for_each_layer_and_clicking_a_frame_shows_it() {
    let (mut h, ids) = with_panel();
    h.get_by_label_contains("No frames yet");
    click(&mut h, "Frames From Layers");
    assert_eq!(timeline(&h).frames.len(), 3);
    click(&mut h, "Animation frame 2");
    assert_eq!(shown(&h, &ids), [false, true, false]);
    assert_eq!(pixel(&h, 5, 5), GREEN);
    click(&mut h, "Animation frame 3");
    assert_eq!(pixel(&h, 5, 5), BLUE);
    // Showing a frame is an undo step like any other change.
    h.state_mut().tab_mut().unwrap().undo();
    settle(&mut h);
    assert_eq!(shown(&h, &ids), [false, true, false]);
}

#[test]
fn frames_are_added_copied_moved_and_deleted() {
    let (mut h, _) = with_panel();
    click(&mut h, "New Frame");
    assert_eq!(timeline(&h).frames.len(), 1);
    click(&mut h, "New Frame");
    click(&mut h, "Duplicate Frame");
    assert_eq!(timeline(&h).frames.len(), 3);
    h.state_mut()
        .tab_mut()
        .unwrap()
        .edit("Time", |d| d.set_frame_delay(2, 700));
    frames(&mut h);
    // The duplicate is selected; move it to the front.
    click(&mut h, "Move Left");
    click(&mut h, "Move Left");
    let times: Vec<u32> = timeline(&h).frames.iter().map(|f| f.delay_ms).collect();
    assert_eq!(times, [700, 100, 100]);
    click(&mut h, "Delete Frame");
    assert_eq!(timeline(&h).frames.len(), 2);
    h.get_by_label_contains("2 frames");
}

#[test]
fn update_frame_keeps_what_the_layers_look_like_now() {
    let (mut h, ids) = with_panel();
    click(&mut h, "New Frame");
    click(&mut h, "New Frame");
    // Show the middle layer in the second frame only.
    h.state_mut().tab_mut().unwrap().edit("Show green", |d| {
        d.layer_mut(ids[0]).unwrap().props.visible = false;
        d.layer_mut(ids[1]).unwrap().props.visible = true;
    });
    frames(&mut h);
    click(&mut h, "Update Frame");
    click(&mut h, "Animation frame 1");
    assert_eq!(pixel(&h, 5, 5), RED);
    click(&mut h, "Animation frame 2");
    assert_eq!(pixel(&h, 5, 5), GREEN);
}

#[test]
fn a_tween_adds_frames_between_the_selected_one_and_the_next() {
    let (mut h, ids) = with_panel();
    click(&mut h, "New Frame");
    h.state_mut().tab_mut().unwrap().edit("Fade", |d| {
        d.layer_mut(ids[0]).unwrap().props.opacity = 0.0;
    });
    frames(&mut h);
    click(&mut h, "New Frame");
    click(&mut h, "Animation frame 1");
    click(&mut h, "Tween Frames");
    let t = timeline(&h);
    assert_eq!(t.frames.len(), 5, "the three that are added by default");
    let opacities: Vec<i32> = t
        .frames
        .iter()
        .map(|f| (f.layers[0].opacity * 100.0).round() as i32)
        .collect();
    assert_eq!(opacities, [100, 75, 50, 25, 0]);
}

#[test]
fn the_last_frame_cannot_be_tweened_or_moved_on() {
    let (mut h, _) = with_panel();
    click(&mut h, "New Frame");
    for label in ["Tween Frames", "Next Frame", "Move Right"] {
        assert!(
            h.get_by_label(label).accesskit_node().is_disabled(),
            "{label} should be grayed out"
        );
    }
}

#[test]
fn playing_walks_through_the_frames_and_leaves_the_picture_alone() {
    let (mut h, ids) = with_panel();
    click(&mut h, "Frames From Layers");
    let before = shown(&h, &ids);
    let history = h.state().tab().unwrap().history.state();
    click(&mut h, "Play");
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..40 {
        h.step();
        if let Some(play) = &h.state().workspace.timeline.play {
            seen.insert(play.at);
        }
    }
    assert!(seen.len() >= 2, "it should have moved on: {seen:?}");
    // The document was not touched by playing.
    assert_eq!(shown(&h, &ids), before);
    assert_eq!(h.state().tab().unwrap().history.state(), history);
    h.get_by_label("Stop").click();
    frames(&mut h);
    assert!(h.state().workspace.timeline.play.is_none());
    assert!(!h.get_by_label("Play").accesskit_node().is_disabled());
}

#[test]
fn an_animation_that_plays_twice_stops_by_itself() {
    let (mut h, _) = with_panel();
    click(&mut h, "Frames From Layers");
    h.state_mut().tab_mut().unwrap().edit("Twice", |d| {
        d.set_loops(Some(2));
        for i in 0..3 {
            d.set_frame_delay(i, 20);
        }
    });
    frames(&mut h);
    click(&mut h, "Play");
    for _ in 0..60 {
        h.step();
    }
    assert!(h.state().workspace.timeline.play.is_none());
}

#[test]
fn the_repeat_choice_is_one_undo_step() {
    let (mut h, _) = with_panel();
    click(&mut h, "New Frame");
    h.get_by_label("Repeat").click();
    frames(&mut h);
    h.get_by_label("Once").click();
    frames(&mut h);
    settle(&mut h);
    assert_eq!(timeline(&h).loops, Some(1));
    h.state_mut().tab_mut().unwrap().undo();
    settle(&mut h);
    assert_eq!(timeline(&h).loops, None);
}

#[test]
fn an_animated_gif_is_written_from_the_export_window() {
    let (mut h, _) = with_panel();
    click(&mut h, "Frames From Layers");
    let mut settings = ExportSettings::default();
    settings.estimate.delay = 0.0;
    settings.kind = ExportKind::GifAnimated;
    h.state_mut().dialog = Some(Dialog::Export(settings));
    frames(&mut h);
    assert!(
        h.query_by_label_contains("no animation frames yet")
            .is_none(),
        "there are frames, so no warning"
    );
    let path = temp_path("ui-anim.gif");
    h.state_mut().picker = Box::new(FixedPicker(path.clone()));
    h.get_by_label("Export…").click();
    settle(&mut h);
    let doc = io::open(&path).unwrap().doc;
    assert_eq!(doc.extras.timeline.frames.len(), 3);
}

#[test]
fn a_picture_without_frames_is_told_so_in_the_export_window() {
    let (mut h, _) = with_panel();
    let settings = ExportSettings {
        kind: ExportKind::GifAnimated,
        ..ExportSettings::default()
    };
    h.state_mut().dialog = Some(Dialog::Export(settings));
    frames(&mut h);
    h.get_by_label_contains("no animation frames yet");
}
