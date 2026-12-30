//! Crop: aspect ratios, a turned box, straightening and filling new areas.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, drag, settle, with_document};
use egui::{Event, Key, Modifiers};
use photogon::tools::Tool;
use photogon::tools::crop::refit;
use photogon::tools::crop_options::Ratio;

const GREY: [u8; 4] = [150, 150, 150, 255];

fn grey_document(w: u32, h: u32) -> App {
    let mut h_ = with_document(w, h);
    let tab = h_.state_mut().tab_mut().unwrap();
    let id = tab.doc.active.unwrap();
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            tab.doc.layer_mut(id).unwrap().pixels.set8(x, y, GREY);
        }
    }
    settle(&mut h_);
    h_
}

fn enter(h: &mut App) {
    h.key_press(Key::Enter);
    settle(h);
    for _ in 0..20 {
        h.step();
    }
}

fn size(h: &App) -> (u32, u32) {
    let doc = &h.state().tab().unwrap().doc;
    (doc.width, doc.height)
}

fn steps(h: &App) -> usize {
    h.state().tab().unwrap().history.applied()
}

#[test]
fn a_locked_ratio_shapes_the_box_as_it_is_dragged() {
    let mut h = grey_document(200, 160);
    h.state_mut().tools.options.crop.ratio = Ratio::Square;
    choose(&mut h, Tool::Crop);
    drag(&mut h, (20.0, 30.0), (120.0, 90.0));
    let r = h.state().tools.crop.unwrap().pixels();
    assert_eq!((r.x, r.y), (20, 30));
    assert_eq!(r.w, r.h, "{r:?}");
    enter(&mut h);
    let (w, hh) = size(&h);
    assert_eq!(w, hh);
}

#[test]
fn sixteen_by_nine_fits_the_whole_box_about_its_middle() {
    let mut h = grey_document(200, 160);
    choose(&mut h, Tool::Crop);
    h.step();
    h.step();
    h.state_mut().tools.options.crop.ratio = Ratio::SixteenNine;
    refit(h.state_mut());
    let r = h.state().tools.crop.unwrap().pixels();
    assert_eq!((r.w, r.h), (200, 112));
    assert_eq!(r.y, 24, "centered");
}

#[test]
fn upright_swaps_the_ratio_and_original_follows_the_picture() {
    let mut h = grey_document(200, 100);
    let options = &mut h.state_mut().tools.options.crop;
    options.ratio = Ratio::ThreeTwo;
    options.portrait = true;
    assert_eq!(options.ratio_for((200, 100)), Some(2.0 / 3.0));
    options.ratio = Ratio::Original;
    assert_eq!(options.ratio_for((200, 100)), Some(2.0));
    options.ratio = Ratio::Free;
    assert_eq!(options.ratio_for((200, 100)), None);
}

#[test]
fn straightening_reads_the_angle_from_the_line_that_was_dragged() {
    let mut h = grey_document(300, 200);
    choose(&mut h, Tool::Crop);
    h.step();
    h.step();
    h.state_mut().tools.crop.as_mut().unwrap().straighten = true;
    drag(&mut h, (50.0, 100.0), (250.0, 120.0));
    let c = h.state().tools.crop.unwrap();
    assert!(
        (c.angle - (20.0f32 / 200.0).atan()).abs() < 0.01,
        "{}",
        c.angle
    );
    assert!(!c.straighten, "one line is enough");
    // The box stayed where it was; only its angle changed.
    assert_eq!(c.pixels().w, 300);
}

#[test]
fn a_turned_box_is_applied_as_one_step_and_levels_the_content() {
    let mut h = grey_document(200, 200);
    let theta = 10.0f32.to_radians();
    {
        let tab = h.state_mut().tab_mut().unwrap();
        let id = tab.doc.active.unwrap();
        for x in 0..200i32 {
            let y = 100.0 + theta.tan() * (x as f32 - 100.0);
            for dy in -1..=1 {
                tab.doc.layer_mut(id).unwrap().pixels.set8(
                    x,
                    y.round() as i32 + dy,
                    [0, 0, 0, 255],
                );
            }
        }
    }
    settle(&mut h);
    choose(&mut h, Tool::Crop);
    drag(&mut h, (50.0, 80.0), (150.0, 120.0));
    h.state_mut().tools.crop.as_mut().unwrap().angle = theta;
    let before = steps(&h);
    enter(&mut h);
    assert_eq!(size(&h), (100, 40));
    assert_eq!(steps(&h), before + 1);
    let tab = h.state().tab().unwrap();
    let layer = tab.doc.active_layer().unwrap();
    assert!(layer.pixel8(10, 20)[0] < 100 && layer.pixel8(90, 20)[0] < 100);
    assert!(layer.pixel8(50, 5)[0] > 140);
}

#[test]
fn new_areas_are_transparent_unless_filling_is_on() {
    for fill in [false, true] {
        let mut h = grey_document(100, 60);
        h.state_mut().tools.options.crop.fill = fill;
        choose(&mut h, Tool::Crop);
        // The left side of the box, pulled out past the picture.
        drag(&mut h, (0.0, 30.0), (-20.0, 30.0));
        enter(&mut h);
        assert_eq!(size(&h), (120, 60));
        let layer = h.state().tab().unwrap().doc.active_layer().unwrap();
        let edge = layer.pixel8(5, 30);
        if fill {
            assert!(
                edge[3] > 250 && (i32::from(edge[0]) - 150).abs() < 14,
                "{edge:?}"
            );
        } else {
            assert_eq!(edge[3], 0);
        }
        assert_eq!(layer.pixel8(60, 30), GREY, "the picture is untouched");
    }
}

/// Drags with Ctrl held, as the real window reports it.
fn ctrl_drag(h: &mut App, from: (f32, f32), to: (f32, f32)) {
    h.event(Event::ModifiersChanged(Modifiers::COMMAND));
    h.step();
    drag(h, from, to);
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    h.step();
}

#[test]
fn ctrl_drag_turns_the_box_even_before_it_was_touched() {
    let mut h = grey_document(200, 200);
    choose(&mut h, Tool::Crop);
    assert_eq!(h.state().tools.crop.unwrap().angle, 0.0);
    // From the right of the middle to straight above it.
    ctrl_drag(&mut h, (180.0, 100.0), (100.0, 20.0));
    let c = h.state().tools.crop.unwrap();
    assert!(c.angle.abs() > 1.0, "turned: {}", c.angle);
    assert_eq!(c.pixels().w, 200, "the box was not resized");
}
