//! Tests of where a dropped panel goes.

use super::dragging::*;
use super::layout::{PanelId, Side, Spot};
use super::layout_ops::{Dragged, Target};
use PanelId as P;
use egui::{Rect, pos2, vec2};

/// Two groups in a right-hand column at x 800..1000, one floating group.
fn geometry() -> Geometry {
    let strip = |spot, top: f32, left: f32, tabs: &[PanelId]| {
        let bar = Rect::from_min_size(pos2(left, top), vec2(200.0, 26.0));
        let tab = |(i, id): (usize, &PanelId)| {
            let min = pos2(left + 10.0 + 50.0 * i as f32, top);
            (*id, Rect::from_min_size(min, vec2(50.0, 26.0)))
        };
        Strip {
            spot,
            bar,
            tabs: tabs.iter().enumerate().map(tab).collect(),
            whole: Rect::from_min_size(bar.min, vec2(200.0, 300.0)),
            icons: false,
        }
    };
    let dock = |group| Spot::Dock {
        side: Side::Right,
        column: 0,
        group,
    };
    Geometry {
        strips: vec![
            strip(dock(0), 14.0, 800.0, &[P::Colour, P::Swatches]),
            strip(dock(1), 318.0, 800.0, &[P::Layers, P::Channels]),
            strip(Spot::Float(0), 200.0, 300.0, &[P::Info]),
        ],
        columns: vec![(
            Side::Right,
            0,
            Rect::from_min_max(pos2(800.0, 0.0), pos2(1000.0, 700.0)),
        )],
        canvas: Rect::from_min_max(pos2(80.0, 40.0), pos2(800.0, 700.0)),
        tabs: Vec::new(),
    }
}

#[test]
fn a_strip_takes_the_tab_before_the_one_under_the_pointer() {
    let geo = geometry();
    let what = Dragged::Tab(P::Paths);
    let spot = geo.strips[1].spot;
    let at = |x| target(&geo, what, pos2(x, 330.0));
    assert_eq!(at(820.0), Target::Join { spot, tab: 0 });
    assert_eq!(at(850.0), Target::Join { spot, tab: 1 });
    assert_eq!(at(990.0), Target::Join { spot, tab: 2 });
    let m = mark(&geo, at(990.0));
    assert_eq!(m.line, Some([pos2(910.0, 318.0), pos2(910.0, 344.0)]));
    assert_eq!(m.around, Some(geo.strips[1].bar));
}

#[test]
fn between_groups_a_line_shows_where_the_new_group_goes() {
    let geo = geometry();
    let t = target(&geo, Dragged::Tab(P::Paths), pos2(900.0, 300.0));
    let between = Target::Between {
        side: Side::Right,
        column: 0,
        group: 1,
    };
    assert_eq!(t, between);
    let line = mark(&geo, t).line;
    assert_eq!(line, Some([pos2(800.0, 318.0), pos2(1000.0, 318.0)]));
    let last = target(&geo, Dragged::Tab(P::Paths), pos2(900.0, 690.0));
    assert!(matches!(last, Target::Between { group: 2, .. }));
}

#[test]
fn edges_make_columns_and_anywhere_else_floats() {
    let geo = geometry();
    let at = |x, y| target(&geo, Dragged::Tab(P::Paths), pos2(x, y));
    let column = |side, column| Target::Column { side, column };
    assert_eq!(at(90.0, 300.0), column(Side::Left, 0));
    assert_eq!(at(790.0, 300.0), column(Side::Right, 1));
    assert_eq!(at(804.0, 200.0), column(Side::Right, 1));
    assert_eq!(at(997.0, 200.0), column(Side::Right, 0));
    assert_eq!(at(600.0, 300.0), Target::Float([576.0, 288.0]));
    let m = mark(&geo, column(Side::Right, 1));
    assert_eq!(m.line, Some([pos2(800.0, 0.0), pos2(800.0, 700.0)]));
}

#[test]
fn a_floating_group_takes_tabs_but_not_itself() {
    let geo = geometry();
    let at = pos2(320.0, 210.0);
    let spot = Spot::Float(0);
    let join = target(&geo, Dragged::Tab(P::Paths), at);
    assert_eq!(join, Target::Join { spot, tab: 0 });
    let own = target(&geo, Dragged::Group(P::Info), at);
    assert!(matches!(own, Target::Float(_)));
    // Over its contents nothing docks.
    let over = target(&geo, Dragged::Tab(P::Paths), pos2(320.0, 400.0));
    assert!(matches!(over, Target::Float(_)));
}
