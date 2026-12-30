//! GIF and WebP files with every frame, and what a GIF brings in.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::io::Cursor;

use common::animation::{BLUE, GREEN, RED, animated, colours};
use common::export::{temp, written};
use image::codecs::gif::GifDecoder;
use image::codecs::webp::WebPDecoder;
use image::{AnimationDecoder, ImageDecoder};
use photogon_core::io::{self, ExportFormat, Options, Resize};

#[test]
fn an_animated_gif_holds_every_frame_with_its_time_and_repeat() {
    let mut doc = animated(&[RED, GREEN, BLUE], &[100, 200, 50]);
    doc.set_loops(Some(3));
    let (bytes, notes) = written(&doc, ExportFormat::GifAnimated, Options::default());
    assert!(notes.iter().any(|n| n.contains("256 colors")), "{notes:?}");
    let decoder = GifDecoder::new(Cursor::new(&bytes)).unwrap();
    let frames = decoder.into_frames().collect_frames().unwrap();
    assert_eq!(frames.len(), 3);
    let times: Vec<u32> = frames
        .iter()
        .map(|f| f.delay().numer_denom_ms().0 / f.delay().numer_denom_ms().1)
        .collect();
    assert_eq!(times, [100, 200, 50]);
    let first_pixels: Vec<[u8; 4]> = frames
        .iter()
        .map(|f| f.buffer().get_pixel(0, 0).0)
        .collect();
    assert_eq!(first_pixels, [RED, GREEN, BLUE]);

    // Three plays are written as two repeats, and read back as three plays.
    let path = temp("three.gif");
    io::export(&doc, &path, ExportFormat::GifAnimated).unwrap();
    let back = io::open(&path).unwrap().doc;
    std::fs::remove_file(&path).unwrap();
    let t = &back.extras.timeline;
    assert_eq!(t.loops, Some(3));
    let times: Vec<u32> = t.frames.iter().map(|f| f.delay_ms).collect();
    assert_eq!(times, [100, 200, 50]);
}

#[test]
fn a_gif_that_repeats_for_ever_says_so_when_opened_again() {
    let doc = animated(&[RED, GREEN], &[100, 100]);
    let path = temp("forever.gif");
    io::export(&doc, &path, ExportFormat::GifAnimated).unwrap();
    let back = io::open(&path).unwrap().doc;
    std::fs::remove_file(&path).unwrap();
    assert_eq!(back.extras.timeline.loops, None);
    assert_eq!(back.extras.timeline.frames.len(), 2);
}

#[test]
fn opening_an_animation_makes_a_frame_for_each_layer() {
    let doc = animated(&[RED, GREEN, BLUE], &[100, 100, 100]);
    let path = temp("open.gif");
    io::export(&doc, &path, ExportFormat::GifAnimated).unwrap();
    let back = io::open(&path).unwrap().doc;
    std::fs::remove_file(&path).unwrap();
    assert_eq!(back.layers().count(), 3);
    let frames = &back.extras.timeline.frames;
    assert_eq!(frames.len(), 3);
    for (n, frame) in frames.iter().enumerate() {
        let shown: Vec<bool> = frame.layers.iter().map(|l| l.visible).collect();
        assert_eq!(shown.iter().filter(|v| **v).count(), 1);
        assert!(shown[n], "frame {n} shows layer {n}: {shown:?}");
    }
    // The first frame is the one on the canvas.
    let flat = photogon_core::composite::flatten(&back);
    assert_eq!(flat[0], RED);
}

#[test]
fn an_animated_webp_holds_every_frame_and_the_last_keeps_its_time() {
    let mut doc = animated(&[RED, GREEN, BLUE], &[100, 200, 300]);
    doc.set_loops(Some(2));
    let (bytes, _) = written(&doc, ExportFormat::WebpAnimatedLossless, Options::default());
    let decoder = WebPDecoder::new(Cursor::new(&bytes)).unwrap();
    assert!(decoder.has_animation());
    let frames = decoder.into_frames().collect_frames().unwrap();
    assert_eq!(frames.len(), 3);
    let times: Vec<u32> = frames
        .iter()
        .map(|f| f.delay().numer_denom_ms().0 / f.delay().numer_denom_ms().1)
        .collect();
    assert_eq!(times, [100, 200, 300], "lossless frames, last one included");
    let first: Vec<[u8; 4]> = frames
        .iter()
        .map(|f| f.buffer().get_pixel(0, 0).0)
        .collect();
    assert_eq!(first, [RED, GREEN, BLUE]);

    let path = temp("anim.webp");
    io::export(&doc, &path, ExportFormat::WebpAnimatedLossy(80.0)).unwrap();
    let back = io::open(&path).unwrap().doc;
    std::fs::remove_file(&path).unwrap();
    assert_eq!(back.extras.timeline.frames.len(), 3);
    assert_eq!(back.extras.timeline.loops, Some(2));
}

#[test]
fn a_picture_without_frames_is_written_as_one_and_says_so() {
    let (mut doc, ids) = colours(&[RED]);
    doc.layer_mut(ids[0]).unwrap().props.visible = true;
    for format in [
        ExportFormat::GifAnimated,
        ExportFormat::WebpAnimatedLossless,
    ] {
        let (bytes, notes) = written(&doc, format, Options::default());
        assert!(!bytes.is_empty());
        assert!(
            notes.iter().any(|n| n.contains("no animation frames")),
            "{notes:?}"
        );
    }
}

#[test]
fn every_frame_is_resized_for_the_export() {
    let doc = animated(&[RED, GREEN], &[100, 100]);
    let options = Options {
        resize: Resize::Width(20),
        ..Options::default()
    };
    let (bytes, _) = written(&doc, ExportFormat::GifAnimated, options);
    let decoder = GifDecoder::new(Cursor::new(&bytes)).unwrap();
    assert_eq!(decoder.dimensions(), (20, 15));
    let frames = decoder.into_frames().collect_frames().unwrap();
    assert_eq!(frames.len(), 2);
    assert_eq!(frames[1].buffer().get_pixel(3, 3).0, GREEN);
}
