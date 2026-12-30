//! 0.2 Phase 1: selecting several layers and acting on all of them.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, run_command, with_document};
use egui::Modifiers;
use egui::Role;
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon_core::{IRect, Layer, LayerId};

fn add_square(h: &mut App, name: &str, rect: IRect) -> LayerId {
    let tab = h.state_mut().tab_mut().unwrap();
    let mut layer = Layer::raster(tab.doc.allocate_id(), name);
    layer.write_canvas8(rect, &vec![[200, 0, 0, 255]; rect.area()]);
    let id = tab.doc.insert_above_active(layer);
    h.step();
    id
}

fn three_layers() -> (App, [LayerId; 3]) {
    let mut h = with_document(400, 200);
    let a = add_square(&mut h, "One", IRect::new(10, 10, 20, 20));
    let b = add_square(&mut h, "Two", IRect::new(100, 50, 30, 30));
    let c = add_square(&mut h, "Three", IRect::new(300, 90, 10, 10));
    (h, [a, b, c])
}

fn targets(h: &App) -> Vec<LayerId> {
    h.state().tab().unwrap().targets()
}

fn click_with(h: &mut App, label: &str, mods: Modifiers) {
    h.get_by_role_and_label(Role::Button, label)
        .click_modifiers(mods);
    common::settle(h);
}

#[test]
fn ctrl_and_shift_click_pick_layers() {
    let (mut h, [one, two, three]) = three_layers();
    click_with(&mut h, "Three", Modifiers::NONE);
    assert_eq!(targets(&h), [three]);
    click_with(&mut h, "One", Modifiers::COMMAND);
    assert_eq!(targets(&h), [one, three], "Ctrl-click adds, bottom first");
    click_with(&mut h, "One", Modifiers::COMMAND);
    assert_eq!(targets(&h), [three], "Ctrl-click again takes it out");
    click_with(&mut h, "Three", Modifiers::NONE);
    click_with(&mut h, "One", Modifiers::SHIFT);
    assert_eq!(
        targets(&h),
        [one, two, three],
        "Shift-click picks the range"
    );
    click_with(&mut h, "Two", Modifiers::NONE);
    assert_eq!(targets(&h), [two], "a plain click picks just one");
}

#[test]
fn layer_commands_act_on_the_whole_selection() {
    let (mut h, [one, two, three]) = three_layers();
    click_with(&mut h, "Two", Modifiers::NONE);
    click_with(&mut h, "Three", Modifiers::COMMAND);
    let before = h.state().tab().unwrap().doc.layer_count();
    run_command(&mut h, Command::LayerViaCopy);
    assert_eq!(h.state().tab().unwrap().doc.layer_count(), before + 2);
    run_command(&mut h, Command::Undo);
    assert_eq!(
        h.state().tab().unwrap().doc.layer_count(),
        before,
        "one undo step"
    );
    // Locks reach every picked layer and leave the others alone.
    click_with(&mut h, "Two", Modifiers::NONE);
    click_with(&mut h, "Three", Modifiers::COMMAND);
    run_command(&mut h, Command::LockPixels);
    let doc = &h.state().tab().unwrap().doc;
    assert!(doc.layer(two).unwrap().props.locks.pixels);
    assert!(doc.layer(three).unwrap().props.locks.pixels);
    assert!(!doc.layer(one).unwrap().props.locks.pixels);
    run_command(&mut h, Command::DeleteLayer);
    let doc = &h.state().tab().unwrap().doc;
    assert!(doc.layer(two).is_none() && doc.layer(three).is_none());
    assert!(doc.layer(one).is_some());
}

#[test]
fn align_distribute_link_and_merge() {
    let (mut h, [one, two, three]) = three_layers();
    click_with(&mut h, "Three", Modifiers::NONE);
    click_with(&mut h, "One", Modifiers::SHIFT);
    assert!(Command::DistributeHSpacing.enabled(h.state()));
    run_command(&mut h, Command::DistributeHSpacing);
    let doc = &h.state().tab().unwrap().doc;
    let (a, b, c) = (
        doc.content_bounds(one),
        doc.content_bounds(two),
        doc.content_bounds(three),
    );
    assert_eq!(b.x - a.right(), c.x - b.right());
    run_command(&mut h, Command::AlignTop);
    let doc = &h.state().tab().unwrap().doc;
    assert_eq!(doc.content_bounds(three).y, doc.content_bounds(one).y);
    // Linked layers join any selection that contains one of them.
    run_command(&mut h, Command::LinkLayers);
    click_with(&mut h, "Two", Modifiers::NONE);
    assert_eq!(h.state().tab().unwrap().linked_targets().len(), 3);
    assert_eq!(targets(&h), [two]);
    // Merging the three leaves one layer.
    click_with(&mut h, "Three", Modifiers::NONE);
    click_with(&mut h, "One", Modifiers::SHIFT);
    run_command(&mut h, Command::MergeSelected);
    assert_eq!(
        h.state().tab().unwrap().doc.layer_count(),
        2,
        "Background and the merge"
    );
}

#[test]
fn layers_copy_to_another_document() {
    let (mut h, [_, two, _]) = three_layers();
    click_with(&mut h, "Two", Modifiers::NONE);
    {
        let tab = h.state_mut().tab_mut().unwrap();
        tab.edit("Lock", |d| {
            d.layer_mut(two).unwrap().props.locks.position = true
        });
    }
    run_command(&mut h, Command::CopyLayers);
    assert!(Command::PasteLayers.enabled(h.state()));
    let doc = photogon_core::Document::new(50, 50, Some([255; 4]));
    h.state_mut().new_untitled(doc);
    common::settle(&mut h);
    run_command(&mut h, Command::PasteLayers);
    let doc = &h.state().tab().unwrap().doc;
    let pasted = doc.active_layer().unwrap();
    assert_eq!(pasted.props.name, "Two");
    assert!(pasted.props.locks.position, "locks travel with the layer");
}

#[test]
fn search_narrows_the_list() {
    let (mut h, _) = three_layers();
    h.step();
    let listed = |h: &App, name: &str| h.query_by_role_and_label(Role::Button, name).is_some();
    assert!(listed(&h, "One"));
    h.state_mut().layer_panel.filter.by = photogon::panels::layers::FilterBy::Name;
    h.state_mut().layer_panel.filter.text = "tw".into();
    common::settle(&mut h);
    assert!(listed(&h, "Two"));
    assert!(!listed(&h, "One"));
    h.state_mut().layer_panel.filter.text.clear();
    common::settle(&mut h);
    assert!(listed(&h, "One"));
}
