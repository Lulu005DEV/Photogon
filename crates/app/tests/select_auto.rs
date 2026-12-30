//! Subject, Sky, Remove Background and Focus Area through the app.

#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use common::{App, harness, run_command, settle};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon_core::{Document, IRect};

fn selected(h: &App, x: i32, y: i32) -> u8 {
    let doc = &h.state().tab().unwrap().doc;
    doc.selection.as_ref().map_or(0, |s| s.get(x, y))
}

fn with_pixels(w: u32, h: u32, f: impl Fn(i32, i32) -> [u8; 4]) -> App {
    let mut app = harness();
    let mut doc = Document::new(w, h, Some([255; 4]));
    let id = doc.active.unwrap();
    let rect = IRect::new(0, 0, w as i32, h as i32);
    let data: Vec<[u8; 4]> = (0..h as i32)
        .flat_map(|y| (0..w as i32).map(move |x| (x, y)))
        .map(|(x, y)| f(x, y))
        .collect();
    doc.layer_mut(id).unwrap().write_canvas8(rect, &data);
    app.state_mut().new_untitled(doc);
    settle(&mut app);
    app
}

/// Plain grey with a red square in the middle.
fn subject() -> App {
    with_pixels(200, 200, |x, y| {
        if (70..130).contains(&x) && (70..130).contains(&y) {
            [210, 40, 40, 255]
        } else {
            [150, 150, 150, 255]
        }
    })
}

/// Blue sky over dark green ground.
fn landscape() -> App {
    with_pixels(200, 200, |x, y| {
        if y < 110 {
            let t = (y as f32 / 110.0 * 40.0) as u8;
            [90 + t, 150 + t / 2, 235, 255]
        } else {
            [50, 90 + ((x * 7 + y * 3) % 30) as u8, 45, 255]
        }
    })
}

#[test]
fn select_subject_finds_the_odd_one_out() {
    let mut h = subject();
    run_command(&mut h, Command::SelectSubject);
    assert!(selected(&h, 100, 100) > 200);
    assert!(selected(&h, 20, 20) < 40);
}

#[test]
fn select_sky_takes_the_top_and_leaves_the_ground() {
    let mut h = landscape();
    run_command(&mut h, Command::SelectSky);
    assert!(selected(&h, 100, 20) > 200, "{}", selected(&h, 100, 20));
    assert!(selected(&h, 100, 170) < 40);
}

#[test]
fn select_sky_says_so_when_there_is_none() {
    // Ground all the way up: no sky to find.
    let mut h = with_pixels(200, 200, |x, y| {
        [50, 90 + ((x * 7 + y * 3) % 30) as u8, 45, 255]
    });
    run_command(&mut h, Command::SelectSky);
    assert!(h.state().tab().unwrap().doc.selection.is_none());
    assert!(h.state().status.contains("no sky"), "{}", h.state().status);
}

#[test]
fn remove_background_hides_everything_but_the_subject() {
    let mut h = subject();
    assert!(Command::RemoveBackground.enabled(h.state()));
    run_command(&mut h, Command::RemoveBackground);
    let doc = &h.state().tab().unwrap().doc;
    let layer = doc.active_layer().unwrap();
    let mask = layer.mask.as_ref().expect("a mask was added");
    assert!(mask.get(100, 100) > 200 && mask.get(20, 20) < 40);
    // It is one undo step, and a masked layer cannot do it again.
    assert!(!Command::RemoveBackground.enabled(h.state()));
    run_command(&mut h, Command::Undo);
    assert!(
        h.state()
            .tab()
            .unwrap()
            .doc
            .active_layer()
            .unwrap()
            .mask
            .is_none()
    );
}

/// Fine detail on the left, flat on the right.
fn sharp_and_flat() -> App {
    with_pixels(200, 120, |x, y| {
        if x < 100 {
            let v = if (x / 2 + y / 2) % 2 == 0 { 40 } else { 215 };
            [v, v, v, 255]
        } else {
            [128, 128, 128, 255]
        }
    })
}

#[test]
fn focus_area_selects_where_the_detail_is() {
    let mut h = sharp_and_flat();
    run_command(&mut h, Command::FocusArea);
    settle(&mut h);
    h.get_by_label("OK").click();
    settle(&mut h);
    assert!(selected(&h, 50, 60) > 200, "{}", selected(&h, 50, 60));
    assert!(selected(&h, 150, 60) < 40, "{}", selected(&h, 150, 60));
}
