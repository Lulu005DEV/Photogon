//! Tests of the workspaces, and of reading the layouts 0.2 saved.

#![allow(clippy::unwrap_used)]

use super::layout::{Layout, PanelId as P, Side, Spot};
use super::presets::{BUILT_IN, ESSENTIALS, MINIMAL, Workspaces, built_in};
use crate::settings::Settings;

fn slot(id: &str, place: &str, shown: bool, open: bool) -> serde_json::Value {
    serde_json::json!({"id": id, "place": place, "shown": shown, "open": open,
        "pos": [120.0, 120.0], "size": [280.0, 320.0]})
}

/// The slots of 0.2's Essentials, in its order.
fn old_essentials() -> Vec<serde_json::Value> {
    let mut all: Vec<_> = [
        "Layers",
        "Channels",
        "LayerComps",
        "Properties",
        "Character",
        "Paragraph",
        "WarpText",
        "Glyphs",
        "TypeStyles",
        "Paths",
        "BrushSettings",
        "CloneSource",
        "Measurements",
        "Gradients",
        "Patterns",
        "Colour",
        "Swatches",
    ]
    .iter()
    .map(|id| slot(id, "Right", true, *id == "Layers"))
    .collect();
    all.push(slot("History", "RightBottom", true, true));
    for id in ["Navigator", "Info", "Histogram", "Actions", "Timeline"] {
        all.push(slot(id, "Right", false, false));
    }
    all
}

#[test]
fn every_built_in_has_layers_and_each_panel_at_most_once() {
    for name in BUILT_IN {
        let l = built_in(name).unwrap();
        assert!(l.is_front(P::Layers), "{name}");
        assert_eq!(l.clone().sanitised(), l, "{name} needs no repair");
        if name == MINIMAL {
            let shown: usize = l.groups().iter().map(|(_, g)| g.tabs.len()).sum();
            assert_eq!((shown, l.right.len()), (2, 1), "Layers and Properties");
        } else {
            assert!(l.right[1].icons, "{name} has icons beside the wide column");
        }
    }
    assert!(built_in("nope").is_none());
    assert!(built_in("Photography").unwrap().is_front(P::Histogram));
}

#[test]
fn a_workspace_saved_in_0_2_opens_one_panel_to_a_group_in_the_same_order() {
    let json = serde_json::json!({"slots": [
        slot("Colour", "Left", true, true),
        slot("Properties", "Right", true, false),
        slot("Layers", "Right", true, true),
        slot("WarpText", "Right", true, true),
        slot("FromTheFuture", "Right", true, true),
        slot("History", "RightBottom", true, true),
        slot("Info", "Float", true, true),
        slot("Paths", "Right", false, false),
    ]});
    let l: Layout = serde_json::from_value(json).unwrap();
    let l = l.sanitised();
    let order: Vec<_> = l.right[0].groups.iter().map(|g| g.tabs.clone()).collect();
    assert_eq!(
        order,
        vec![vec![P::Properties], vec![P::Layers], vec![P::History]]
    );
    assert!(l.right[0].groups[0].collapsed && !l.right[0].groups[1].collapsed);
    assert_eq!(l.left[0].groups[0].tabs, vec![P::Colour]);
    assert_eq!(l.floats[0].group.tabs, vec![P::Info]);
    assert_eq!(l.floats[0].pos, [120.0, 120.0]);
    assert!(!l.is_shown(P::Paths));
    // A panel that was closed goes back into the column it was in.
    let mut l = l;
    l.show(P::Paths);
    assert!(matches!(
        l.find(P::Paths),
        Some((
            Spot::Dock {
                side: Side::Right,
                column: 0,
                ..
            },
            0
        ))
    ));
}

#[test]
fn settings_from_0_2_that_nobody_rearranged_get_the_new_layout() {
    let settings = |slots: Vec<serde_json::Value>| -> Settings {
        let json = serde_json::json!({"layout": {"slots": slots}});
        serde_json::from_value(json).unwrap()
    };
    assert_eq!(
        settings(old_essentials()).layout,
        built_in(ESSENTIALS).unwrap()
    );
    // Moving one panel is enough to keep the old arrangement.
    let mut moved = old_essentials();
    moved.swap(0, 1);
    let kept = settings(moved).layout;
    assert_eq!(kept.right[0].groups[0].tabs, vec![P::Channels]);
    assert_eq!(kept.right[0].groups.len(), 17);
}

#[test]
fn panels_as_0_3_4_shipped_them_get_the_heights_of_now() {
    let settings = |layout: &Layout| -> Settings {
        serde_json::from_value(serde_json::json!({"layout": layout})).unwrap()
    };
    let now = built_in(ESSENTIALS).unwrap();
    let mut old = now.clone();
    for (g, h) in old.right[0].groups.iter_mut().zip([230.0, 230.0, 330.0]) {
        g.height = h;
    }
    old.right[0].width = 333.0;
    let read = settings(&old).layout;
    assert_eq!(read.right[0].groups, now.right[0].groups);
    assert_eq!(read.right[0].width, 333.0, "the rest is yours");
    // A border that was moved stays where it is.
    old.right[0].groups[0].height = 200.0;
    old.right[0].groups[1].height = 260.0;
    assert_eq!(settings(&old).layout, old);
}

#[test]
fn a_layout_survives_the_settings_file() {
    let mut l = built_in("Typography").unwrap();
    l.float(P::Info, [300.0, 200.0]);
    l.hide(P::Glyphs);
    let text = serde_json::to_string(&l).unwrap();
    let back: Layout = serde_json::from_str(&text).unwrap();
    assert_eq!(back, l);
    // A panel this version does not know is dropped, not fatal.
    let odd = text.replacen("\"Layers\"", "\"FromTheFuture\"", 1);
    let odd: Layout = serde_json::from_str(&odd).unwrap();
    assert!(!odd.is_shown(P::Layers) && odd.is_shown(P::Channels));
}

#[test]
fn saving_keeps_a_copy_and_cannot_take_a_built_in_name() {
    let mut w = Workspaces::default();
    let mut l = Layout::default();
    l.hide(P::Layers);
    assert!(!w.save("Painting", &l));
    assert!(!w.save("  ", &l));
    assert!(w.save("Mine", &l));
    assert_eq!(w.current, "Mine");
    assert_eq!(w.layout_of("Mine"), Some(l));
    assert!(w.names().ends_with(&["Mine".to_owned()]));
    assert!(w.delete("Mine"));
    assert_eq!(w.current, ESSENTIALS);
    assert!(!w.delete("Painting"));
}

#[test]
fn an_unknown_current_name_falls_back_to_essentials() {
    let w = Workspaces {
        current: "Gone".into(),
        saved: Vec::new(),
    };
    assert_eq!(w.sanitised().current, ESSENTIALS);
}
