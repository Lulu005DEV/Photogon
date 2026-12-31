//! 32-bit pictures hold amounts of light: layers mix as light does, and what
//! is brighter than white is never clipped.

#![allow(clippy::unwrap_used)]

use photogon_core::blend::BlendMode;
use photogon_core::composite::{render, render_look};
use photogon_core::doc::LayerKind;
use photogon_core::fill::Fill;
use photogon_core::filter::fx::{Fx, FxKind};
use photogon_core::filter::{Filter, apply_to_layer};
use photogon_core::io::{ExportFormat, project, psd};
use photogon_core::mode::ModeRequest;
use photogon_core::paint::{BrushSettings, Stroke, StrokeMode};
use photogon_core::tile::Pixels;
use photogon_core::transfer::srgb_to_linear;
use photogon_core::{Depth, Document, IRect, Layer, LayerId, io};

const AREA: IRect = IRect {
    x: 0,
    y: 0,
    w: 40,
    h: 30,
};

/// One layer of light: 4 all over, with a brighter spot.
fn bright() -> (Document, LayerId) {
    let mut doc = Document::new(40, 30, Some([255; 4]));
    doc.set_depth(Depth::Float);
    let id = doc.active.unwrap();
    let light = |i: usize| {
        let (x, y) = (i % 40, i / 40);
        let v = if (10..16).contains(&x) && (8..14).contains(&y) {
            32.0
        } else {
            4.0
        };
        [v, v, v, 1.0]
    };
    let data: Vec<_> = (0..AREA.area()).map(light).collect();
    doc.layer_mut(id).unwrap().write_canvas(AREA, &data);
    (doc, id)
}

fn top(doc: &mut Document, color: [f32; 4], mode: BlendMode) -> LayerId {
    let mut layer = Layer::raster(doc.allocate_id(), "Top");
    layer.pixels = Pixels::new(doc.store());
    layer.pixels.write_rect(AREA, &vec![color; AREA.area()]);
    layer.props.blend = mode;
    doc.insert_top(layer)
}

fn at(doc: &Document, x: i32, y: i32) -> [f32; 4] {
    render(doc, IRect::new(x, y, 1, 1))[0]
}

#[test]
fn going_to_32_bits_and_back_changes_nothing_to_the_eye() {
    let mut doc = Document::new(40, 30, Some([200, 120, 30, 255]));
    let before = render_look(&doc, AREA);
    doc.set_depth(Depth::Float);
    assert!(doc.is_light() && doc.info.linear);
    let v = at(&doc, 3, 3);
    assert!((v[0] - srgb_to_linear(200.0 / 255.0)).abs() < 1e-5, "{v:?}");
    let after = render_look(&doc, AREA);
    let near = before[0]
        .iter()
        .zip(after[0])
        .all(|(a, b)| (a - b).abs() < 1e-5);
    assert!(near, "{:?} {:?}", before[0], after[0]);
    doc.set_depth(Depth::Eight);
    assert!(!doc.is_light());
    let pixel = doc.active_layer().unwrap().pixel8(5, 5);
    assert_eq!(pixel, [200, 120, 30, 255]);
}

#[test]
fn layers_add_up_as_light_beyond_white() {
    let (mut doc, _) = bright();
    let id = top(&mut doc, [2.0, 0.5, 0.0, 1.0], BlendMode::LinearDodge);
    assert_eq!(at(&doc, 1, 1), [6.0, 4.5, 4.0, 1.0]);
    doc.layer_mut(id).unwrap().props.blend = BlendMode::Multiply;
    assert_eq!(at(&doc, 1, 1), [8.0, 2.0, 0.0, 1.0]);
    // Half of a layer is half of its light.
    let props = &mut doc.layer_mut(id).unwrap().props;
    (props.blend, props.opacity) = (BlendMode::Normal, 0.5);
    let half = at(&doc, 1, 1);
    assert!((half[0] - 3.0).abs() < 1e-3 && (half[2] - 2.0).abs() < 1e-3);
    let flat = doc.flatten_image();
    assert_eq!(doc.layer(flat).unwrap().read_canvas(AREA)[0], half);
}

#[test]
fn colors_of_fills_and_brushes_are_turned_into_light() {
    let (mut doc, id) = bright();
    let gray = srgb_to_linear(128.0 / 255.0);
    let kind = LayerKind::Fill(Box::new(Fill::Solid([128, 128, 128, 255])));
    let fill = Layer::new(doc.allocate_id(), "Fill", kind);
    let fill = doc.insert_top(fill);
    assert!((at(&doc, 2, 2)[1] - gray).abs() < 1e-5);
    doc.remove(fill);
    let brush = BrushSettings {
        size: 12.0,
        ..Default::default()
    };
    let mut stroke = Stroke::begin(
        &mut doc,
        id,
        StrokeMode::Paint([128, 128, 128, 255]),
        brush,
        (30.0, 20.0),
    )
    .unwrap();
    stroke.finish(&mut doc);
    assert!((at(&doc, 30, 20)[0] - gray).abs() < 1e-4);
    assert_eq!(at(&doc, 2, 2)[0], 4.0);
}

#[test]
fn filters_do_not_clip_highlights() {
    let basic = [
        Filter::GaussianBlur { radius: 2.0 },
        Filter::BoxBlur { radius: 2 },
        Filter::MotionBlur {
            angle: 30.0,
            distance: 5,
        },
        Filter::UnsharpMask {
            radius: 1.5,
            amount: 1.0,
            threshold: 0,
        },
    ];
    let more = FxKind::ALL.iter().filter(|k| {
        let keeps = !matches!(k, FxKind::Clouds | FxKind::DifferenceClouds);
        keeps && **k != FxKind::HdrToning && bright().0.offers_filter(**k)
    });
    let all: Vec<_> = basic
        .into_iter()
        .chain(more.map(|k| Filter::Fx(Fx::new(*k))))
        .collect();
    assert!(all.len() > 10);
    for f in all {
        let (mut doc, id) = bright();
        apply_to_layer(&mut doc, id, f);
        let far = at(&doc, 34, 25)[1];
        assert!(far > 3.5, "{f:?}: {far} is left of 4");
        // The smallest around a pixel leaves nothing of a small spot.
        if f != Filter::Fx(Fx::new(FxKind::Minimum)) {
            let most = render(&doc, AREA).iter().map(|p| p[1]).fold(0.0, f32::max);
            assert!(most > 4.2, "{f:?}: the spot is {most}");
        }
    }
}

#[test]
fn files_give_back_the_very_same_light() {
    let (mut doc, _) = bright();
    top(&mut doc, [0.25, 0.5, 9.0, 0.5], BlendMode::Normal);
    let want: Vec<_> = doc.layers().map(|l| l.read_canvas(AREA)).collect();
    let read = |d: &Document| d.layers().map(|l| l.read_canvas(AREA)).collect::<Vec<_>>();
    let loaded = project::from_bytes(&project::to_bytes(&doc).unwrap()).unwrap();
    assert!(loaded.doc.is_light());
    assert_eq!(read(&loaded.doc), want);
    let loaded = psd::from_bytes(&psd::to_bytes(&doc).unwrap().0).unwrap();
    assert!(loaded.doc.is_light());
    assert_eq!(read(&loaded.doc), want);
    // OpenEXR holds the picture, multiplied by its coverage.
    let path = std::env::temp_dir().join(format!("photogon-light-{}.exr", std::process::id()));
    io::export(&doc, &path, ExportFormat::Exr).unwrap();
    let back = io::open(&path).unwrap().doc;
    let _ = std::fs::remove_file(&path);
    assert!(back.is_light());
    let (a, b) = (at(&doc, 12, 10), at(&back, 12, 10));
    assert!(
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-3),
        "{a:?} {b:?}"
    );
}

#[test]
fn older_projects_mix_as_they_did_until_they_are_changed() {
    let (mut doc, _) = bright();
    doc.info.linear = false;
    let bytes = project::to_bytes(&doc).unwrap();
    let mut old = project::from_bytes(&bytes).unwrap().doc;
    assert!(!old.is_light() && old.depth == Depth::Float);
    assert!(old.info.mode.has_blend(old.is_light(), BlendMode::Overlay));
    let seen = render_look(&old, AREA)[0][0];
    old.become_light();
    assert!((render_look(&old, AREA)[0][0] - seen).abs() < 1e-3);
    assert!(!old.info.mode.has_blend(old.is_light(), BlendMode::Overlay));
}

#[test]
fn modes_without_32_bits_go_down_to_16() {
    let (mut doc, _) = bright();
    doc.convert_mode(&ModeRequest::Gray).unwrap();
    assert!(doc.is_light());
    assert!((at(&doc, 1, 1)[0] - 4.0).abs() < 1e-3);
    doc.convert_mode(&ModeRequest::Cmyk).unwrap();
    assert_eq!(doc.depth, Depth::Sixteen);
    assert!(!doc.set_depth(Depth::Float));
}
