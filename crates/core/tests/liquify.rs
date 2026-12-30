//! Liquify (basic) on a layer.

#![allow(clippy::unwrap_used)]

use photogon_core::Document;
use photogon_core::IRect;
use photogon_core::doc::{SmartFilter, SmartWork};
use photogon_core::filter::liquify::{self, Brush, Hold, Mesh, Preview, Tool, apply};
use photogon_core::select::{self, SelectOp};

const BRUSH: Brush = Brush {
    radius: 30.0,
    density: 0.5,
    pressure: 1.0,
    rate: 1.0,
    pin: false,
};

/// Black picture with a white vertical stripe at x 45 to 49.
fn striped() -> Document {
    let mut d = Document::new(100, 100, Some([0, 0, 0, 255]));
    let l = d.active_layer_mut().unwrap();
    for y in 0..100 {
        for x in 45..50 {
            l.pixels.set8(x, y, [255, 255, 255, 255]);
        }
    }
    d
}

fn level(d: &Document, x: i32, y: i32) -> i32 {
    i32::from(d.active_layer().unwrap().pixels.get8(x, y)[0])
}

#[test]
fn an_untouched_mesh_changes_nothing() {
    let mut d = striped();
    let id = d.active.unwrap();
    assert!(!apply(&mut d, id, &Mesh::new(100, 100)));
}

#[test]
fn pushing_right_carries_the_stripe_with_the_brush() {
    let mut d = striped();
    let id = d.active.unwrap();
    let mut mesh = Mesh::new(100, 100);
    mesh.push((47.0, 50.0), (67.0, 50.0), BRUSH);
    assert!(apply(&mut d, id, &mesh));
    let whites: Vec<i32> = (0..100).filter(|&x| level(&d, x, 50) > 128).collect();
    let centre = whites.iter().sum::<i32>() as f32 / whites.len().max(1) as f32;
    assert!(centre > 53.0, "the stripe was at 47 and moved to {centre}");
    assert!(level(&d, 40, 50) < 10);
    assert_eq!(level(&d, 5, 5), 0, "far from the brush nothing moved");
    assert_eq!(level(&d, 95, 95), 0);
}

#[test]
fn the_selection_limits_the_warp() {
    let mut d = striped();
    let id = d.active.unwrap();
    let shape = select::rectangle(IRect::new(0, 0, 100, 20), d.canvas());
    select::apply(&mut d, shape, SelectOp::Replace, 0.0);
    let mut mesh = Mesh::new(100, 100);
    mesh.push((47.0, 50.0), (67.0, 50.0), BRUSH);
    assert!(apply(&mut d, id, &mesh));
    assert_eq!(level(&d, 55, 50), 0, "outside the selection stays put");
    assert_eq!(level(&d, 47, 50), 255);
}

#[test]
fn the_preview_shows_what_the_full_size_result_will_show() {
    let mut d = striped();
    let id = d.active.unwrap();
    let preview = Preview::new(&d, id, 50).unwrap();
    assert_eq!(preview.factor, 2);
    let mut mesh = Mesh::new(100, 100);
    for _ in 0..30 {
        mesh.stamp(Tool::Bloat, (47.0, 50.0), BRUSH);
    }
    let small = preview.render(&mesh);
    let row = 25 * preview.image.width;
    let wide = small[row..row + preview.image.width]
        .iter()
        .filter(|p| p[0] > 0.5)
        .count();
    // The stripe is five pixels wide: two or three preview pixels.
    assert!(
        wide > 3,
        "the bloated stripe is wider in the preview: {wide}"
    );
    assert!(apply(&mut d, id, &mesh));
    let full = (0..100).filter(|&x| level(&d, x, 50) > 128).count();
    assert!(full > 7, "and in the layer: {full}");
}

#[test]
fn pinned_edges_stay_and_loose_ones_come_inside() {
    let gap = |pin: bool| {
        let mut d = Document::new(100, 100, Some([200, 60, 60, 255]));
        let id = d.active.unwrap();
        d.layer_mut(id).unwrap().props.background = false;
        let mut mesh = Mesh::new(100, 100);
        mesh.push((0.0, 50.0), (25.0, 50.0), Brush { pin, ..BRUSH });
        assert!(apply(&mut d, id, &mesh));
        d.active_layer().unwrap().pixels.get(1, 50)[3]
    };
    assert_eq!(gap(true), 1.0);
    assert!(gap(false) < 0.5, "the edge was pushed in");
}

#[test]
fn a_mesh_goes_to_a_file_and_onto_a_picture_of_another_size() {
    let mut mesh = Mesh::new(100, 100);
    mesh.push((47.0, 50.0), (67.0, 50.0), BRUSH);
    mesh.freeze(Hold::Replace, |x, _| if x > 80.0 { 1.0 } else { 0.0 });
    let path = std::env::temp_dir().join(format!("photogon-{}.mesh", std::process::id()));
    liquify::save(&path, &mesh).unwrap();
    assert_eq!(liquify::load(&path).unwrap(), mesh);
    std::fs::write(&path, "{\"look\": 5}").unwrap();
    assert!(liquify::load(&path).is_err());
    std::fs::remove_file(&path).unwrap();
    let twice = mesh.fitted(200, 200);
    let (a, b) = (mesh.at(60.0, 50.0), twice.at(120.0, 100.0));
    assert!((a[0] * 2.0 - b[0]).abs() < 0.5, "{a:?} {b:?}");
    assert_eq!(twice.held(180.0, 20.0), 1.0);
}

#[test]
fn the_ways_to_freeze_combine_like_selections() {
    let mut mesh = Mesh::new(100, 100);
    let left = |x: f32, _: f32| if x < 60.0 { 1.0 } else { 0.0 };
    let right = |x: f32, _: f32| if x > 30.0 { 1.0 } else { 0.0 };
    let mut see = |how, want: [f32; 3]| {
        mesh.freeze(Hold::Replace, left);
        mesh.freeze(how, right);
        let held = [15.0, 45.0, 85.0].map(|x| mesh.held(x, 50.0));
        assert_eq!(held, want, "{how:?}");
    };
    see(Hold::Add, [1.0, 1.0, 1.0]);
    see(Hold::Subtract, [1.0, 0.0, 0.0]);
    see(Hold::Intersect, [0.0, 1.0, 0.0]);
    see(Hold::Exclude, [1.0, 0.0, 1.0]);
}

#[test]
fn on_a_smart_object_the_strokes_are_a_filter() {
    let mut d = striped();
    let id = d.active.unwrap();
    assert!(d.convert_to_smart(id));
    let id = d.active.unwrap();
    let mut mesh = Mesh::new(100, 100);
    mesh.push((47.0, 50.0), (67.0, 50.0), BRUSH);
    assert!(d.apply_work(id, &mesh.clone().into()));
    assert!(level(&d, 47, 50) < 128, "bent");
    let text = serde_json::to_string(&SmartFilter::new(mesh)).unwrap();
    let back: SmartFilter = serde_json::from_str(&text).unwrap();
    assert!(matches!(back.work, SmartWork::Liquify(_)));
    d.edit_smart_filters(id, Vec::clear);
    assert_eq!(level(&d, 47, 50), 255, "and straight again");
}

#[test]
fn the_preview_has_the_colors_of_the_picture_in_every_mode() {
    use photogon_core::mode::ModeRequest;
    for mode in [ModeRequest::Cmyk, ModeRequest::Lab] {
        let mut d = Document::new(40, 40, Some([60, 120, 40, 255]));
        d.convert_mode(&mode).unwrap();
        let p = Preview::new(&d, d.active.unwrap(), 20).unwrap().image.data[210];
        let far = (p[0] - 0.235).abs() + (p[1] - 0.47).abs() + (p[2] - 0.157).abs();
        assert!(far < 0.1, "{mode:?}: {p:?}");
    }
}
