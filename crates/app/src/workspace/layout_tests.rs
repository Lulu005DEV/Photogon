//! Tests of the panel layout: moving, closing, reopening.

#![allow(clippy::unwrap_used)]

use super::layout::{Group, Layout, PanelId, Side, Spot};
use super::layout_ops::{Dragged, Target};
use PanelId as P;

fn right(column: usize, group: usize) -> Spot {
    Spot::Dock {
        side: Side::Right,
        column,
        group,
    }
}

fn tabs(l: &Layout, spot: Spot) -> Vec<PanelId> {
    l.group(spot).unwrap().tabs.clone()
}

#[test]
fn essentials_has_three_groups_and_a_column_of_icons() {
    let l = Layout::default();
    assert_eq!(l.right.len(), 2);
    assert_eq!(
        tabs(&l, right(0, 0)),
        vec![P::Colour, P::Swatches, P::Gradients, P::Patterns]
    );
    assert_eq!(tabs(&l, right(0, 1)), vec![P::Properties, P::Adjustments]);
    assert_eq!(
        tabs(&l, right(0, 2)),
        vec![P::Layers, P::Channels, P::Paths]
    );
    assert!(l.right[1].icons && !l.right[0].icons);
    assert!(l.is_front(P::Layers) && !l.is_front(P::Channels));
    assert!(l.is_shown(P::History) && !l.is_front(P::History), "an icon");
    assert_eq!(l.clone().sanitised(), l);
}

#[test]
fn a_tab_joins_another_group_where_it_is_dropped() {
    let mut l = Layout::default();
    let spot = right(0, 2);
    l.place(Dragged::Tab(P::Swatches), Target::Join { spot, tab: 1 });
    assert_eq!(
        tabs(&l, spot),
        vec![P::Layers, P::Swatches, P::Channels, P::Paths]
    );
    assert!(l.is_front(P::Swatches));
    assert_eq!(
        tabs(&l, right(0, 0)),
        vec![P::Colour, P::Gradients, P::Patterns]
    );
    // Within its own group it changes its place among the tabs.
    l.place(Dragged::Tab(P::Layers), Target::Join { spot, tab: 3 });
    assert_eq!(
        tabs(&l, spot),
        vec![P::Swatches, P::Channels, P::Layers, P::Paths]
    );
}

#[test]
fn a_whole_group_moves_and_leaves_nothing_behind() {
    let mut l = Layout::default();
    let between = Target::Between {
        side: Side::Right,
        column: 0,
        group: 0,
    };
    l.place(Dragged::Group(P::Channels), between);
    assert_eq!(
        tabs(&l, right(0, 0)),
        vec![P::Layers, P::Channels, P::Paths]
    );
    assert_eq!(l.right[0].groups.len(), 3);
    assert_eq!(
        l.group(right(0, 0)).unwrap().height,
        310.0,
        "keeps its size"
    );
    // Every group out of the wide column: the column goes too.
    for id in [P::Layers, P::Colour, P::Properties] {
        l.place(Dragged::Group(id), Target::Float([10.0, 20.0]));
    }
    assert_eq!((l.right.len(), l.floats.len()), (1, 3));
    assert!(l.right[0].icons, "the icons are left");
}

#[test]
fn a_group_dropped_on_itself_stays() {
    let mut l = Layout::default();
    let was = l.clone();
    let spot = right(0, 1);
    l.place(Dragged::Group(P::Properties), Target::Join { spot, tab: 0 });
    assert_eq!(l, was);
    // A tab of its own next to itself also changes nothing.
    l.place(
        Dragged::Tab(P::Info),
        Target::Join {
            spot: right(1, 3),
            tab: 1,
        },
    );
    assert_eq!(l, was);
}

#[test]
fn new_columns_open_on_either_side() {
    let mut l = Layout::default();
    let left = |column| Target::Column {
        side: Side::Left,
        column,
    };
    l.place(Dragged::Tab(P::Paths), left(0));
    l.place(Dragged::Tab(P::Channels), left(9));
    assert_eq!(l.left.len(), 2);
    assert_eq!(l.left[0].groups[0].tabs, vec![P::Paths]);
    assert_eq!(l.left[1].groups[0].tabs, vec![P::Channels]);
}

#[test]
fn a_closed_panel_comes_back_to_its_group_in_its_place() {
    let mut l = Layout::default();
    let was = l.clone();
    l.hide(P::Channels);
    assert!(!l.is_shown(P::Channels));
    l.show(P::Channels);
    assert_eq!(
        tabs(&l, right(0, 2)),
        vec![P::Layers, P::Channels, P::Paths]
    );
    assert!(l.is_front(P::Channels));
    // A whole group closed one by one and opened again in another order.
    l.hide_group(P::Layers);
    assert_eq!(l.right[0].groups.len(), 2);
    for id in [P::Paths, P::Layers, P::Channels] {
        l.show(id);
    }
    assert_eq!(l.right[0].groups.len(), 3);
    let mut back = tabs(&l, right(0, 2));
    back.sort_by_key(|p| p.title());
    assert_eq!(back, vec![P::Channels, P::Layers, P::Paths]);
    // A column that went away comes back as it was.
    l.hide(P::History);
    assert_eq!(l.right.len(), 1);
    l.show(P::Actions);
    assert!(l.right[1].icons && l.right[1].icon_width == was.right[1].icon_width);
    // The next one goes into the same column, not into another one.
    l.show(P::History);
    assert_eq!((l.right.len(), l.right[1].groups.len()), (2, 2));
}

#[test]
fn a_panel_with_no_place_floats_and_a_float_remembers_its_place() {
    let mut l = Layout::default();
    l.show(P::Timeline);
    assert!(matches!(l.find(P::Timeline), Some((Spot::Float(0), 0))));
    assert_eq!(l.floats[0].size, P::Timeline.float_size());
    l.floats[0].pos = [300.0, 400.0];
    l.hide(P::Timeline);
    assert!(l.floats.is_empty());
    l.show(P::Timeline);
    assert_eq!(l.floats[0].pos, [300.0, 400.0]);
    l.float(P::Notes, [5.0, 6.0]);
    assert_eq!(l.floats[1].group, Group::new(&[P::Notes], 260.0));
}

#[test]
fn folding_a_group_and_a_column() {
    let mut l = Layout::default();
    l.toggle_collapsed(P::Layers);
    assert!(!l.is_front(P::Layers));
    l.show(P::Layers);
    assert!(l.is_front(P::Layers), "showing a panel opens its group");
    l.toggle_icons(P::Layers);
    assert!(l.right[0].icons && !l.is_front(P::Layers));
}

#[test]
fn wild_numbers_and_repeats_are_put_right() {
    let mut l = Layout::default();
    l.right[0].width = f32::NAN;
    l.right[0].groups[0].front = 99;
    l.right[0].groups[1].tabs.push(P::Layers);
    l.floats.push(super::layout::Floating {
        group: Group::new(&[P::History, P::Notes], f32::INFINITY),
        pos: [f32::NAN, 1e9],
        size: [0.0, 0.0],
    });
    let l = l.sanitised();
    assert!(l.right[0].width >= 200.0);
    assert!(l.right[0].groups[0].front < 4);
    let layers = l
        .groups()
        .iter()
        .filter(|(_, g)| g.tabs.contains(&P::Layers))
        .count();
    assert_eq!(layers, 1, "each panel once");
    let f = &l.floats[0];
    assert_eq!(
        f.group.tabs,
        vec![P::Notes],
        "History is in the icon column"
    );
    assert!(f.pos.iter().chain(&f.size).all(|v| v.is_finite()) && f.size[1] >= 90.0);
}

#[test]
fn titles_are_unique_and_found_again() {
    for &id in PanelId::ALL {
        assert_eq!(PanelId::from_title(id.title()), Some(id));
        assert!(!id.tab().contains("(basic)"));
    }
    assert_eq!(PanelId::from_title("Nothing"), None);
}
