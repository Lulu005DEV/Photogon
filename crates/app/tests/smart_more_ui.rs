//! 0.3 Phase 15: smart filters in the Layers panel with their mask, bends
//! that can be changed again, and taking a smart object apart.

#![allow(clippy::unwrap_used)]

mod common;

use common::layer_rows::rect;
use common::mouse::{click_with, double_click, hold_drag, let_go};
use common::picker::FixedPicker;
use common::{App, choose, drag, pixel, run_command, settle, temp_path, with_document};
use egui::{Modifiers, PointerButton, pos2};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command as C;
use photogon::tools::Tool;
use photogon::transforming::Mode;
use photogon_core::doc::{Bend, SmartSpec, SmartWork};
use photogon_core::{Document, IRect, LayerKind};

const BLACK: [u8; 4] = [0, 0, 0, 255];
const WHITE: [u8; 4] = [255; 4];

fn press(h: &mut App, label: &str) {
    h.get_by_label(label).click();
    settle(h);
}

/// A white page with a black square from 20 to 60 on a smart object.
fn square() -> App {
    let mut h = with_document(100, 100);
    run_command(&mut h, C::NewLayer);
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (20.0, 20.0), (60.0, 60.0));
    run_command(&mut h, C::FillForeground);
    run_command(&mut h, C::Deselect);
    run_command(&mut h, C::ConvertToSmart);
    h
}

fn doc(h: &App) -> &Document {
    &h.state().tab().unwrap().doc
}

fn spec(h: &App) -> &SmartSpec {
    match &doc(h).active_layer().unwrap().props.kind {
        LayerKind::Smart(spec) => spec,
        other => panic!("not a smart object: {other:?}"),
    }
}

fn names(h: &App) -> Vec<&'static str> {
    let list = spec(h).filters.iter();
    list.map(|f| photogon::commands::smart::title_of(&f.work))
        .collect()
}

#[test]
fn an_adjustment_is_kept_and_a_double_click_changes_it() {
    let mut h = square();
    run_command(&mut h, C::Threshold);
    press(&mut h, "OK");
    run_command(&mut h, C::Invert);
    assert_eq!(names(&h), ["Threshold", "Invert"]);
    assert_eq!(pixel(&h, 40, 40), WHITE, "inverted");
    // The one applied last is on top.
    let (top, below) = (
        rect(&h, "Invert of Layer 1"),
        rect(&h, "Threshold of Layer 1"),
    );
    assert!(top.top() < below.top());
    double_click(&mut h, below.center());
    settle(&mut h);
    let dialog = h.state().dialog.is_some();
    assert!(dialog, "the settings are open again");
    press(&mut h, "OK");
    assert_eq!(spec(&h).filters.len(), 2, "changed, not added");
    assert!(matches!(spec(&h).filters[0].work, SmartWork::Adjust(_)));
}

#[test]
fn filters_are_dragged_to_another_place_and_layer() {
    let mut h = square();
    common::only_panel(&mut h, photogon::workspace::layout::PanelId::Layers);
    run_command(&mut h, C::Invert);
    run_command(&mut h, C::GaussianBlur);
    press(&mut h, "OK");
    let from = rect(&h, "Invert of Layer 1").center();
    let onto = rect(&h, "Gaussian Blur of Layer 1");
    let to = pos2(onto.center().x, onto.top() + 2.0);
    hold_drag(&mut h, from, to, PointerButton::Primary, Modifiers::NONE);
    let_go(&mut h, to, PointerButton::Primary);
    assert_eq!(names(&h), ["Gaussian Blur", "Invert"]);
    // Alt+drag onto a copy of the object adds one more there.
    run_command(&mut h, C::SmartViaCopy);
    let copy = doc(&h).active.unwrap();
    let name = doc(&h).layer(copy).unwrap().props.name.clone();
    let from = rect(&h, "Invert of Layer 1").center();
    let to = rect(&h, &format!("Row of {name}")).center();
    hold_drag(&mut h, from, to, PointerButton::Primary, Modifiers::ALT);
    let_go(&mut h, to, PointerButton::Primary);
    h.state_mut().tab_mut().unwrap().doc.active = Some(copy);
    assert_eq!(names(&h), ["Gaussian Blur", "Invert", "Invert"]);
}

#[test]
fn a_selection_is_the_mask_and_the_brush_paints_on_it() {
    let mut h = square();
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (0.0, 0.0), (100.0, 40.0));
    run_command(&mut h, C::Invert);
    assert!(doc(&h).selection.is_none());
    assert_eq!(pixel(&h, 40, 30), WHITE, "inverted");
    assert_eq!(pixel(&h, 40, 50), BLACK, "outside the selection");
    let cell = rect(&h, "Edit filter mask of Layer 1").center();
    click_with(&mut h, cell, Modifiers::NONE);
    let tab = h.state().tab().unwrap();
    assert_eq!(tab.filter_mask_target(), doc(&h).active);
    // The whole mask filled with white shows the filter everywhere.
    h.state_mut().background = WHITE;
    run_command(&mut h, C::FillBackground);
    assert_eq!(pixel(&h, 40, 50), WHITE);
    choose(&mut h, Tool::Brush);
    h.state_mut().foreground = BLACK;
    h.state_mut().tools.options.brush.size = 20.0;
    drag(&mut h, (40.0, 30.0), (42.0, 30.0));
    assert_eq!(pixel(&h, 41, 30), BLACK, "black on the mask hides it");
    assert!(doc(&h).active_layer().unwrap().mask.is_none());
    run_command(&mut h, C::Undo);
    assert_eq!(pixel(&h, 41, 30), WHITE);
    // Clicking the layer's own thumbnail lets the mask go.
    press(&mut h, "Edit pixels of Layer 1");
    assert!(h.state().tab().unwrap().mask_target().is_none());
}

#[test]
fn a_bend_is_kept_and_goes_on_from_the_original() {
    let mut h = square();
    photogon::transforming::begin_with(h.state_mut(), Mode::Distort, false);
    settle(&mut h);
    drag(&mut h, (60.0, 20.0), (60.0, 40.0));
    press(&mut h, "Apply (Enter)");
    assert!(matches!(spec(&h).bend, Some(Bend::Corners(_))));
    assert_eq!(pixel(&h, 55, 25), WHITE, "the corner came down");
    assert_eq!(pixel(&h, 25, 50), BLACK);
    // Free Transform shows the same corners, and nothing changes by itself.
    let before = spec(&h).clone();
    photogon::transforming::begin(h.state_mut());
    settle(&mut h);
    let session = h.state().transform.as_ref().unwrap();
    assert!((session.corners()[1].y - 40.0).abs() < 0.6);
    press(&mut h, "Apply (Enter)");
    assert_eq!(*spec(&h), before);
    // Reset Transform gives the square back, as sharp as it was.
    run_command(&mut h, C::ResetTransform);
    assert!(spec(&h).bend.is_none());
    let layer = doc(&h).active_layer().unwrap();
    assert_eq!(layer.pixel_bounds().w, 40);
    assert!(!C::ResetTransform.enabled(h.state()));
}

#[test]
fn contents_are_exported_and_come_back_as_layers() {
    let mut h = square();
    let path = temp_path("contents.png");
    h.state_mut().picker = Box::new(FixedPicker(path.clone()));
    run_command(&mut h, C::ExportContents);
    settle(&mut h);
    let inside = photogon_core::io::open(&path).unwrap().doc;
    assert_eq!((inside.width, inside.height), (40, 40));
    run_command(&mut h, C::ConvertToLayers);
    let layer = doc(&h).active_layer().unwrap();
    assert!(matches!(layer.props.kind, LayerKind::Raster));
    assert_eq!(layer.pixel_bounds(), IRect::new(20, 20, 40, 40));
}
