//! The Red Eye tool in the app.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, drag, pixel, settle, with_document};
use photogon::tools::Tool;

const RED: [u8; 4] = [225, 45, 40, 255];

/// A skin-coloured picture with a red disc of radius 6 at (40, 30).
fn eye() -> App {
    let mut h = with_document(80, 60);
    let tab = h.state_mut().tab_mut().unwrap();
    let id = tab.doc.active.unwrap();
    let layer = tab.doc.layer_mut(id).unwrap();
    for y in 0..60i32 {
        for x in 0..80i32 {
            let near = f64::from(x - 40).hypot(f64::from(y - 30)) <= 6.0;
            layer
                .pixels
                .set8(x, y, if near { RED } else { [205, 160, 140, 255] });
        }
    }
    settle(&mut h);
    h
}

fn steps(h: &App) -> usize {
    h.state().tab().unwrap().history.applied()
}

fn finish(h: &mut App) {
    settle(h);
    for _ in 0..20 {
        h.step();
    }
}

#[test]
fn a_click_on_the_red_makes_a_dark_pupil_in_one_step() {
    let mut h = eye();
    let before = steps(&h);
    choose(&mut h, Tool::RedEye);
    drag(&mut h, (41.0, 31.0), (41.0, 31.0));
    finish(&mut h);
    let p = pixel(&h, 40, 30);
    assert!(
        p[0] < 140 && i32::from(p[0]) - i32::from(p[1].max(p[2])) < 12,
        "{p:?}"
    );
    assert_eq!(steps(&h), before + 1);
    h.state_mut().tab_mut().unwrap().undo();
    assert_eq!(pixel(&h, 40, 30), RED);
}

#[test]
fn a_click_where_nothing_is_red_says_so_and_adds_no_step() {
    let mut h = eye();
    h.state_mut().tools.options.red_eye.pupil = 6;
    let before = steps(&h);
    choose(&mut h, Tool::RedEye);
    drag(&mut h, (5.0, 5.0), (5.0, 5.0));
    finish(&mut h);
    assert_eq!(steps(&h), before);
    assert!(h.state().status.contains("no red"), "{}", h.state().status);
}
