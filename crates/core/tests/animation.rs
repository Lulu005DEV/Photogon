//! The frame timeline: frames as layer states, tweening, the project file and
//! the PSD warning.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::animation::{BLUE, GREEN, RED, animated, colours, visible};
use common::export::temp;
use photogon_core::doc::MAX_FRAMES;
use photogon_core::io::{project, psd};

#[test]
fn a_frame_remembers_how_the_layers_were_and_brings_it_back() {
    let (mut doc, ids) = colours(&[RED, GREEN]);
    doc.layer_mut(ids[0]).unwrap().props.visible = true;
    doc.add_frame(usize::MAX, 100).unwrap();
    doc.layer_mut(ids[0]).unwrap().props.visible = false;
    doc.layer_mut(ids[1]).unwrap().props.visible = true;
    doc.layer_mut(ids[1]).unwrap().props.opacity = 0.5;
    doc.layer_mut(ids[1]).unwrap().props.offset = (4, 5);
    doc.add_frame(usize::MAX, 200).unwrap();
    assert_eq!(doc.extras.timeline.frames.len(), 2);
    assert_eq!(doc.extras.timeline.duration_ms(), 300);

    assert!(doc.show_frame(0));
    assert!(visible(&doc, ids[0]) && !visible(&doc, ids[1]));
    assert!(doc.show_frame(1));
    let green = doc.layer(ids[1]).unwrap();
    assert!(!visible(&doc, ids[0]) && green.props.visible);
    assert_eq!((green.props.opacity, green.props.offset), (0.5, (4, 5)));
    assert!(!doc.show_frame(2), "there is no third frame");
}

#[test]
fn frames_are_made_copied_moved_updated_and_removed() {
    let (mut doc, ids) = colours(&[RED]);
    assert_eq!(
        doc.add_frame(99, 100),
        Some(0),
        "past the end means the end"
    );
    assert_eq!(doc.add_frame(0, 300), Some(0), "or any place before it");
    assert_eq!(doc.extras.timeline.frames[0].delay_ms, 300);
    assert_eq!(doc.duplicate_frame(0), Some(1));
    assert_eq!(doc.extras.timeline.frames.len(), 3);
    assert!(doc.move_frame(0, 2));
    let times: Vec<u32> = doc
        .extras
        .timeline
        .frames
        .iter()
        .map(|f| f.delay_ms)
        .collect();
    assert_eq!(times, [300, 100, 300]);
    doc.layer_mut(ids[0]).unwrap().props.visible = true;
    assert!(doc.update_frame(1));
    assert!(doc.extras.timeline.frames[1].layers[0].visible);
    assert!(!doc.extras.timeline.frames[0].layers[0].visible);
    assert!(doc.remove_frame(1));
    assert!(!doc.remove_frame(2) && !doc.update_frame(2) && !doc.move_frame(0, 2));
    assert_eq!(doc.extras.timeline.frames.len(), 2);
}

#[test]
fn times_and_the_number_of_frames_stay_in_range() {
    let (mut doc, _) = colours(&[RED]);
    doc.add_frame(0, 1).unwrap();
    doc.add_frame(0, 9_999_999).unwrap();
    assert_eq!(doc.extras.timeline.frames[0].delay_ms, 60_000);
    assert_eq!(doc.extras.timeline.frames[1].delay_ms, 10);
    assert!(doc.set_frame_delay(1, 5));
    assert_eq!(doc.extras.timeline.frames[1].delay_ms, 10);
    doc.set_loops(Some(0));
    assert_eq!(doc.extras.timeline.loops, Some(1));
    doc.set_loops(None);
    assert_eq!(doc.extras.timeline.loops, None);
    while doc.add_frame(0, 100).is_some() {}
    assert_eq!(doc.extras.timeline.frames.len(), MAX_FRAMES);
    assert_eq!(doc.duplicate_frame(0), None);
}

#[test]
fn a_tween_moves_and_fades_in_even_steps() {
    let (mut doc, ids) = colours(&[RED, GREEN]);
    // Red stays shown and slides right; green is shown only in the last frame.
    doc.layer_mut(ids[0]).unwrap().props.visible = true;
    doc.add_frame(usize::MAX, 80).unwrap();
    {
        let red = doc.layer_mut(ids[0]).unwrap();
        red.props.offset = (8, 0);
        red.props.opacity = 0.0;
    }
    doc.layer_mut(ids[1]).unwrap().props.visible = true;
    doc.add_frame(usize::MAX, 500).unwrap();

    assert_eq!(doc.tween(0, 3), 3);
    let frames = &doc.extras.timeline.frames;
    assert_eq!(frames.len(), 5);
    let red = |n: usize| frames[n].layers[0];
    let green = |n: usize| frames[n].layers[1];
    assert_eq!(
        [1, 2, 3].map(|n| red(n).offset.0),
        [2, 4, 6],
        "a quarter, a half and three quarters of the way"
    );
    assert_eq!(
        [1, 2, 3].map(|n| (red(n).opacity * 100.0).round() as i32),
        [75, 50, 25]
    );
    // Green was hidden at the start: it is shown at once and fades in.
    assert!(green(1).visible && !green(0).visible);
    assert_eq!(
        [1, 2, 3].map(|n| (green(n).opacity * 100.0).round() as i32),
        [25, 50, 75]
    );
    assert!(
        [1, 2, 3].iter().all(|n| frames[*n].delay_ms == 80),
        "new frames stay as long as the one they follow"
    );
    // Nothing to tween towards after the last frame; nothing from no frame.
    assert_eq!(doc.tween(4, 2), 0);
    assert_eq!(doc.tween(9, 2), 0);
}

#[test]
fn a_frame_document_is_the_picture_as_that_frame_shows_it() {
    let doc = animated(&[RED, GREEN, BLUE], &[100, 100, 100]);
    let second = doc.frame_document(1).unwrap();
    let flat = photogon_core::composite::flatten(&second);
    assert_eq!(flat[0], GREEN);
    assert!(doc.frame_document(3).is_none());
    // Looking left the document as it was: the last frame's layer is the one shown.
    let shown: Vec<bool> = doc.root().iter().map(|id| visible(&doc, *id)).collect();
    assert_eq!(shown, [false, false, true]);
}

#[test]
fn the_timeline_is_kept_in_the_project_file() {
    let mut doc = animated(&[RED, GREEN, BLUE], &[100, 250, 40]);
    doc.set_loops(Some(4));
    let path = temp("timeline.photogon");
    project::save(&doc, &path).unwrap();
    let back = project::load(&path).unwrap().doc;
    std::fs::remove_file(&path).unwrap();
    assert_eq!(back.extras.timeline, doc.extras.timeline);
    assert_eq!(back.extras.timeline.loops, Some(4));
}

#[test]
fn a_psd_says_the_timeline_is_not_kept() {
    let doc = animated(&[RED, GREEN], &[100, 100]);
    let (_, warnings) = psd::to_bytes(&doc).unwrap();
    assert!(
        warnings.iter().any(|w| w.contains("animation timeline")),
        "{warnings:?}"
    );
}

#[test]
fn frames_can_be_made_from_the_layers() {
    let (mut doc, ids) = colours(&[RED, GREEN, BLUE]);
    doc.add_frame(0, 500).unwrap();
    assert_eq!(
        doc.frames_from_layers(120),
        3,
        "the old frames are replaced"
    );
    let frames = &doc.extras.timeline.frames;
    assert!(frames.iter().all(|f| f.delay_ms == 120));
    for (n, frame) in frames.iter().enumerate() {
        let shown: Vec<bool> = frame.layers.iter().map(|l| l.visible).collect();
        assert_eq!(shown, [n == 0, n == 1, n == 2]);
    }
    // The first frame is on the canvas afterwards.
    assert!(visible(&doc, ids[0]) && !visible(&doc, ids[1]) && !visible(&doc, ids[2]));
}
