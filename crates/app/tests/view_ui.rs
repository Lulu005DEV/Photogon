//! 0.3 Phase 6: zooming and scrolling, what the View menu shows and hides,
//! single channels, guides from a layout or a shape, and the tab's title.

#![allow(clippy::unwrap_used)]

mod common;

use common::layer_rows::picture;
use common::mouse::{double_click, hold_drag, let_go};
use common::{App, choose, click, frames, run, screen, settle, with_document};
use egui::{Event, Key, Modifiers, MouseWheelUnit, PointerButton, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use photogon::canvas::view::View;
use photogon::commands::Command;
use photogon::tools::Tool;

fn view(h: &App) -> View {
    h.state().tab().unwrap().view
}

fn hold(h: &mut App, modifiers: Modifiers) {
    h.input_mut()
        .events
        .push(Event::ModifiersChanged(modifiers));
    h.step();
}

fn wheel(h: &mut App, by: f32, modifiers: Modifiers) {
    hold(h, modifiers);
    let at = view(h).area.center();
    h.input_mut().events.push(Event::PointerMoved(at));
    h.step();
    h.input_mut().events.push(Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: vec2(0.0, by),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers,
    });
    h.run_steps(20);
    hold(h, Modifiers::NONE);
    settle(h);
}

fn title(h: &App) -> String {
    let node = h.get_by_label_contains(" @ ");
    node.accesskit_node().label().unwrap()
}

#[test]
fn ctrl_scrolls_sideways_and_alt_zooms() {
    let mut h = with_document(2400, 1800);
    run(&mut h, Command::ZoomActual);
    let before = view(&h);
    wheel(&mut h, -60.0, Modifiers::NONE);
    let down = view(&h);
    assert!(down.center.y > before.center.y && down.center.x == before.center.x);
    wheel(&mut h, -60.0, Modifiers::COMMAND);
    let across = view(&h);
    assert_eq!(across.zoom, before.zoom, "Ctrl no longer zooms");
    assert!(across.center.x > down.center.x && across.center.y == down.center.y);
    wheel(&mut h, 60.0, Modifiers::ALT);
    assert!(view(&h).zoom > before.zoom);
}

#[test]
fn fit_on_screen_enlarges_and_100_percent_goes_back() {
    let mut h = with_document(200, 150);
    assert_eq!(view(&h).zoom, 1.0, "a small picture opens at 100%");
    run(&mut h, Command::ZoomFit);
    assert!(view(&h).zoom > 2.0, "{}", view(&h).zoom);
    run(&mut h, Command::ZoomDouble);
    assert_eq!(view(&h).zoom, 2.0);
    let icon = h.get_by_label_contains("Hand").rect().center();
    double_click(&mut h, icon);
    frames(&mut h);
    assert!(view(&h).zoom > 2.0, "the Hand icon fits");
    let icon = h.get_by_label_contains("Zoom Tool (Z)").rect().center();
    double_click(&mut h, icon);
    settle(&mut h);
    assert_eq!(view(&h).zoom, 1.0, "the Zoom icon is 100%");
}

#[test]
fn space_with_ctrl_or_alt_clicks_to_zoom() {
    let mut h = with_document(640, 420);
    choose(&mut h, Tool::Brush);
    let at = screen(&h, 320.0, 210.0);
    for (held, want) in [(Modifiers::COMMAND, 2.0), (Modifiers::ALT, 1.0)] {
        hold(&mut h, held);
        h.input_mut().events.push(Event::Key {
            key: Key::Space,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: held,
        });
        h.step();
        hold_drag(&mut h, at, at, PointerButton::Primary, held);
        let_go(&mut h, at, PointerButton::Primary);
        h.input_mut().events.push(Event::Key {
            key: Key::Space,
            physical_key: None,
            pressed: false,
            repeat: false,
            modifiers: Modifiers::NONE,
        });
        settle(&mut h);
        h.run_steps(40);
        assert!((view(&h).zoom - want).abs() < 0.01, "{}", view(&h).zoom);
    }
    assert_eq!(common::steps(&h), 0, "nothing was painted");
}

#[test]
fn extras_hides_everything_and_brings_back_what_was_shown() {
    let mut h = with_document(640, 420);
    let shown = |h: &App| {
        let g = &h.state().settings.guides;
        (g.guides_shown(), g.grid_shown(), g.shows(|s| s.pixel_grid))
    };
    run(&mut h, Command::ViewGrid);
    assert_eq!(shown(&h), (true, true, true));
    h.key_press_modifiers(Modifiers::COMMAND, Key::H);
    settle(&mut h);
    assert_eq!(shown(&h), (false, false, false));
    h.key_press_modifiers(Modifiers::COMMAND, Key::H);
    settle(&mut h);
    assert_eq!(shown(&h), (true, true, true));
    run(&mut h, Command::ShowPixelGrid);
    assert_eq!(shown(&h), (true, true, false));
}

#[test]
fn a_mirrored_view_changes_no_pixel_and_tools_still_hit() {
    let mut h = with_document(640, 420);
    run(&mut h, Command::ViewFlip);
    assert!(view(&h).flip);
    let (left, right) = (screen(&h, 0.0, 0.0), screen(&h, 640.0, 0.0));
    assert!(left.x > right.x);
    choose(&mut h, Tool::RectSelect);
    common::drag(&mut h, (100.0, 50.0), (300.0, 200.0));
    let doc = &h.state().tab().unwrap().doc;
    let area = photogon_core::select::bounds(doc).unwrap();
    assert_eq!(area, photogon_core::IRect::new(100, 50, 200, 150));
    run(&mut h, Command::ViewFlip);
    assert!(!view(&h).flip);
}

#[test]
fn ctrl_and_a_number_show_one_channel() {
    let mut h = with_document(640, 420);
    let plate = |h: &App| h.state().tab().unwrap().proof.plate;
    assert!(plate(&h).is_none());
    h.key_press_modifiers(Modifiers::COMMAND, Key::Num4);
    settle(&mut h);
    let green = plate(&h);
    assert!(green.is_some());
    h.key_press_modifiers(Modifiers::COMMAND, Key::Num3);
    settle(&mut h);
    assert!(plate(&h).is_some() && plate(&h) != green);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Num2);
    settle(&mut h);
    assert!(plate(&h).is_none());
}

#[test]
fn a_guide_layout_and_a_shape_make_guides() {
    let mut h = with_document(640, 420);
    let count = |h: &App| h.state().tab().unwrap().doc.extras.marks.guides.len();
    run(&mut h, Command::NewGuideLayout);
    click(&mut h, "OK");
    settle(&mut h);
    let made = count(&h);
    assert!(made > 8, "{made} guides for eight columns");
    run(&mut h, Command::Undo);
    assert_eq!(count(&h), 0, "one step");
    choose(&mut h, Tool::Rectangle);
    common::drag(&mut h, (100.0, 50.0), (300.0, 200.0));
    run(&mut h, Command::GuidesFromShape);
    assert_eq!(count(&h), 4);
}

#[test]
fn the_tab_names_the_layer_the_mode_and_unsaved_changes() {
    let (mut h, _) = picture();
    let name = h.state().tab().unwrap().name.clone();
    assert_eq!(title(&h), format!("{name} @ 100% (Three, RGB/8)"));
    run(&mut h, Command::NewLayer);
    frames(&mut h);
    assert!(title(&h).ends_with("RGB/8) *"), "{}", title(&h));
    run(&mut h, Command::ZoomDouble);
    assert!(title(&h).contains("@ 200% ("), "{}", title(&h));
}
