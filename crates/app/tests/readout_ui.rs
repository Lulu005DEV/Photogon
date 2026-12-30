//! 0.3 Phase 6: the numbers beside the pointer, and Preferences > Interface
//! > Show Transformation Values.

#![allow(clippy::unwrap_used)]

mod common;

use common::layer_rows::picture;
use common::mouse::{hold_drag, let_go};
use common::{App, choose, frames, run, screen, settle};
use egui::{Key, Modifiers, PointerButton};
use egui_kittest::kittest::Queryable;
use photogon::canvas::readout::lines;
use photogon::commands::Command;
use photogon::settings::view::ReadoutSpot;
use photogon::tools::Tool;
use photogon_core::units::Unit;

/// The numbers while the button is still down at the end of a drag.
fn during(h: &mut App, from: (f32, f32), to: (f32, f32)) -> Vec<String> {
    let (a, b) = (screen(h, from.0, from.1), screen(h, to.0, to.1));
    hold_drag(h, a, b, PointerButton::Primary, Modifiers::NONE);
    let found = lines(h.state()).unwrap_or_default();
    let_go(h, b, PointerButton::Primary);
    assert!(lines(h.state()).is_none(), "gone when the drag is over");
    // The next press must not count as a double click.
    h.run_steps(40);
    found
}

#[test]
fn drawing_shows_the_size() {
    let (mut h, _) = picture();
    choose(&mut h, Tool::RectSelect);
    let found = during(&mut h, (50.0, 60.0), (250.0, 160.0));
    assert_eq!(found, ["W: 200 px", "H: 100 px"]);
    // Inside the selection its outline moves.
    let found = during(&mut h, (100.0, 100.0), (120.0, 85.0));
    assert_eq!(found, ["ΔX: 20 px", "ΔY: -15 px"]);
    choose(&mut h, Tool::Rectangle);
    let found = during(&mut h, (30.0, 30.0), (90.0, 110.0));
    assert_eq!(found, ["W: 60 px", "H: 80 px"]);
    choose(&mut h, Tool::Crop);
    frames(&mut h);
    let found = during(&mut h, (0.0, 210.0), (140.0, 210.0));
    assert_eq!(found, ["W: 500 px", "H: 420 px"]);
}

#[test]
fn moving_shows_the_distance_in_the_unit_of_the_rulers() {
    let (mut h, _) = picture();
    choose(&mut h, Tool::Move);
    let found = during(&mut h, (420.0, 220.0), (450.0, 214.0));
    assert_eq!(found, ["ΔX: 30 px", "ΔY: -6 px"]);
    h.state_mut().settings.guides.ruler_unit = Unit::Millimetres;
    h.state_mut().tab_mut().unwrap().doc.info.dpi = 25.4;
    let found = during(&mut h, (450.0, 214.0), (460.0, 214.0));
    assert_eq!(found, ["ΔX: 10.00 mm", "ΔY: 0.00 mm"]);
}

#[test]
fn transforming_shows_percentages_and_the_angle() {
    let (mut h, _) = picture();
    run(&mut h, Command::FreeTransform);
    // Layer Three is 100 × 100 at (400, 200).
    let found = during(&mut h, (500.0, 250.0), (550.0, 250.0));
    assert_eq!(found, ["W: 150.0%", "H: 100.0%"]);
    let found = during(&mut h, (420.0, 220.0), (425.0, 240.0));
    assert_eq!(found, ["ΔX: 5 px", "ΔY: 20 px"]);
    // From right of the middle to below it: a quarter turn.
    let found = during(&mut h, (610.0, 270.0), (480.0, 400.0));
    assert_eq!(found, ["Angle: 90.0°"]);
    h.key_press(Key::Escape);
    settle(&mut h);
}

#[test]
fn the_preference_moves_the_box_or_hides_it() {
    let (mut h, _) = picture();
    assert_eq!(h.state().settings.view.readout, ReadoutSpot::TopRight);
    run(&mut h, Command::Preferences);
    h.get_by_label("Interface").click();
    frames(&mut h);
    h.get_by_label("Show Transformation Values").click();
    frames(&mut h);
    h.get_by_label("Never").click();
    frames(&mut h);
    h.get_by_label("OK").click();
    settle(&mut h);
    assert_eq!(h.state().settings.view.readout, ReadoutSpot::Never);
}
