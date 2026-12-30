//! Guides and snapping: finding the nearest line, the tie rules, moving things
//! to line up, smart guides, and how guides follow the picture and the file.

#![allow(clippy::unwrap_used)]

use photogon_core::doc::{Guide, Orientation, SliceFormat};
use photogon_core::history::History;
use photogon_core::io::project;
use photogon_core::snap::{Grid, Kind, SnapTo, Targets, smart_align};
use photogon_core::text::FontLibrary;
use photogon_core::transform::{Turn, crop, turn_image};
use photogon_core::{Document, IRect, Layer, LayerId};

fn only(guides: bool, grid: bool) -> SnapTo {
    SnapTo {
        guides,
        grid,
        layers: false,
        slices: false,
        bounds: false,
    }
}

fn with_layer(doc: &mut Document, rect: IRect) -> LayerId {
    let mut layer = Layer::raster(doc.allocate_id(), "box");
    layer.write_canvas8(rect, &vec![[255, 0, 0, 255]; rect.area()]);
    doc.insert_above_active(layer)
}

#[test]
fn a_point_snaps_to_a_guide_only_when_close_enough() {
    let mut doc = Document::new(200, 100, None);
    doc.extras.marks.add_guide(Guide::vertical(50.0));
    doc.extras.marks.add_guide(Guide::horizontal(20.0));
    let t = Targets::gather(&doc, only(true, false), Grid::default(), &[]);
    let near = t.point((53.0, 22.5), 4.0);
    assert_eq!((near.x, near.y), (50.0, 20.0));
    assert_eq!(near.on_x, Some((50.0, Kind::Guide)));
    let far = t.point((57.0, 30.0), 4.0);
    assert_eq!((far.x, far.y, far.on_x, far.on_y), (57.0, 30.0, None, None));
}

#[test]
fn the_grid_has_lines_every_spacing_over_subdivisions() {
    let doc = Document::new(200, 100, None);
    let grid = Grid {
        spacing: 40.0,
        subdivisions: 4,
    };
    assert_eq!(grid.step(), 10.0);
    let t = Targets::gather(&doc, only(false, true), grid, &[]);
    assert_eq!(t.snap_x(93.0, 4.0), Some((90.0, Kind::Grid)));
    assert_eq!(t.snap_x(96.0, 4.0), Some((100.0, Kind::Grid)));
    assert_eq!(t.snap_x(97.5, 3.0), Some((100.0, Kind::Grid)));
    assert_eq!(t.snap_y(13.0, 4.0), Some((10.0, Kind::Grid)));
    // Far from every line (the lines are 10 apart, the reach only 2).
    assert_eq!(t.snap_x(95.0, 2.0), None);
}

#[test]
fn a_guide_beats_the_grid_and_the_nearer_line_beats_the_further() {
    let mut doc = Document::new(200, 100, None);
    doc.extras.marks.add_guide(Guide::vertical(30.0));
    let t = Targets::gather(&doc, only(true, true), Grid::default(), &[]);
    // The grid has a line at 32 and the guide is at 30; both are within reach
    // of 31, equally far, and the guide wins.
    assert_eq!(t.snap_x(31.0, 3.0), Some((30.0, Kind::Guide)));
    // Nearer is better than a higher kind: 33 is one from the grid line at 32.
    assert_eq!(t.snap_x(33.0, 3.0), Some((32.0, Kind::Grid)));
}

#[test]
fn the_borders_of_the_picture_and_of_slices_are_lines_too() {
    let mut doc = Document::new(200, 100, None);
    let canvas = doc.canvas();
    doc.extras
        .marks
        .add_slice(IRect::new(20, 10, 60, 30), canvas, SliceFormat::Png);
    let to = SnapTo {
        guides: false,
        grid: false,
        layers: false,
        slices: true,
        bounds: true,
    };
    let t = Targets::gather(&doc, to, Grid::default(), &[]);
    assert_eq!(t.snap_x(198.0, 4.0), Some((200.0, Kind::Bounds)));
    assert_eq!(t.snap_y(2.0, 4.0), Some((0.0, Kind::Bounds)));
    assert_eq!(t.snap_x(82.0, 4.0), Some((80.0, Kind::Slice)));
    assert_eq!(t.snap_y(38.0, 4.0), Some((40.0, Kind::Slice)));
}

#[test]
fn layer_edges_are_lines_except_for_the_layers_being_moved() {
    let mut doc = Document::new(200, 100, None);
    let moving = with_layer(&mut doc, IRect::new(100, 40, 30, 20));
    with_layer(&mut doc, IRect::new(10, 10, 20, 20));
    let on = SnapTo {
        guides: false,
        grid: false,
        layers: true,
        slices: false,
        bounds: false,
    };
    let t = Targets::gather(&doc, on, Grid::default(), &[]);
    assert_eq!(t.snap_x(102.0, 4.0), Some((100.0, Kind::Layer)));
    let t = Targets::gather(&doc, on, Grid::default(), &[moving]);
    assert_eq!(t.snap_x(102.0, 4.0), None, "the moving layer is left out");
    assert_eq!(t.snap_x(31.0, 4.0), Some((30.0, Kind::Layer)));
}

#[test]
fn a_span_moves_its_start_middle_or_end_to_the_nearest_line() {
    let mut doc = Document::new(200, 100, None);
    doc.extras.marks.add_guide(Guide::vertical(100.0));
    let t = Targets::gather(&doc, only(true, false), Grid::default(), &[]);
    // The middle of 70..126 is 98, two short of the guide.
    let shift = t.span(true, 70.0, 126.0, 4.0).unwrap();
    assert_eq!(shift.by, 2.0);
    // The end of 40..97 is three short.
    assert_eq!(t.span(true, 40.0, 97.0, 4.0).unwrap().by, 3.0);
    assert!(t.span(true, 10.0, 30.0, 4.0).is_none());
    assert!(
        t.span(false, 10.0, 30.0, 4.0).is_none(),
        "no horizontal guide"
    );
}

#[test]
fn smart_guides_pull_edges_and_middles_together_and_list_the_lines() {
    let others = [IRect::new(100, 100, 50, 50)];
    // The moving box's left edge is 3 short of the other's left edge.
    let a = smart_align(IRect::new(97, 10, 20, 20), &others, 5.0);
    assert_eq!((a.dx, a.dy), (3.0, 0.0));
    assert!(a.lines.iter().any(|l| l.vertical && l.at == 100.0));
    // Middles line up too: 125 is the other's middle, ours is 123.
    let b = smart_align(IRect::new(113, 10, 20, 20), &others, 5.0);
    assert_eq!(b.dx, 2.0);
    // A vertical line runs from the higher box to the lower one.
    let line = b.lines.iter().find(|l| l.vertical).unwrap();
    assert_eq!((line.from, line.to), (10.0, 150.0));
    // Nothing near: nothing moves and nothing is drawn.
    let none = smart_align(IRect::new(0, 0, 10, 10), &others, 5.0);
    assert_eq!((none.dx, none.dy), (0.0, 0.0));
    assert!(none.lines.is_empty());
}

#[test]
fn guides_are_saved_with_the_project_and_old_projects_have_none() {
    let mut doc = Document::new(100, 80, None);
    doc.extras.marks.add_guide(Guide::vertical(12.5));
    doc.extras.marks.add_guide(Guide::horizontal(40.0));
    let loaded = project::from_bytes(&project::to_bytes(&doc).unwrap()).unwrap();
    assert_eq!(loaded.doc.extras.marks.guides, doc.extras.marks.guides);
    let old = include_bytes!("fixtures/project-0.1.0.lamina");
    let loaded = project::from_bytes(old).unwrap();
    assert!(loaded.doc.extras.marks.guides.is_empty());
}

#[test]
fn guides_follow_a_crop_and_a_turn() {
    let mut doc = Document::new(100, 80, None);
    doc.extras.marks.add_guide(Guide::vertical(50.0));
    doc.extras.marks.add_guide(Guide::horizontal(10.0));
    assert!(crop(&mut doc, IRect::new(20, 0, 60, 60), true));
    let g = &doc.extras.marks.guides;
    assert_eq!(g[0], Guide::vertical(30.0));
    assert_eq!(g.len(), 2);
    let mut fonts = FontLibrary::new(Vec::new());
    turn_image(&mut doc, Turn::Clockwise, &mut fonts);
    let g = &doc.extras.marks.guides;
    assert_eq!(g[0].orientation, Orientation::Horizontal);
    assert_eq!(g[0].at, 30.0);
    // The horizontal guide at 10 became a vertical one at 60 - 10.
    assert_eq!(g[1], Guide::vertical(50.0));
}

#[test]
fn a_guide_change_is_one_undo_step() {
    let mut doc = Document::new(100, 80, None);
    let mut history = History::default();
    let before = doc.clone();
    doc.extras.marks.add_guide(Guide::vertical(20.0));
    assert!(history.commit("New Guide", &before, &doc));
    assert!(history.undo(&mut doc));
    assert!(doc.extras.marks.guides.is_empty());
    assert!(history.redo(&mut doc));
    assert_eq!(doc.extras.marks.guides, vec![Guide::vertical(20.0)]);
}
