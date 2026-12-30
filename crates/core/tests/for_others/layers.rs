//! Pixels: layers, groups, clipping, blend modes, masks and smart objects.

use photogon_core::blend::BlendMode;
use photogon_core::doc::{CombineOp, PenPath, VectorMask};
use photogon_core::filter::Filter;
use photogon_core::{Document, IRect, Plane};

use super::pictures::{SIZE, disc, outline, paper};

pub fn plain() -> Document {
    let mut doc = paper();
    disc(&mut doc, "Red", (150, 150), 90, [220, 30, 40]);
    let half = disc(&mut doc, "Half", (250, 200), 100, [30, 200, 80]);
    let hidden = disc(&mut doc, "Hidden", (400, 100), 80, [0, 0, 0]);
    let named = disc(
        &mut doc,
        "Größe \u{65E5}\u{672C} \u{1F3A8}",
        (560, 380),
        70,
        [250, 220, 40],
    );
    doc.layer_mut(half).unwrap().props.opacity = 0.5;
    doc.layer_mut(hidden).unwrap().props.visible = false;
    doc.layer_mut(named).unwrap().props.advanced.fill = 0.8;
    doc
}

pub fn groups() -> Document {
    let mut doc = paper();
    let base = disc(&mut doc, "Base", (200, 200), 120, [240, 200, 60]);
    let clip = disc(&mut doc, "Clipped", (290, 200), 110, [60, 90, 220]);
    doc.layer_mut(clip).unwrap().props.clipped = true;
    let inner = doc.group_layers(&[base, clip]).unwrap();
    doc.layer_mut(inner).unwrap().props.name = "Inner".into();
    let dark = disc(&mut doc, "Multiplied", (420, 220), 130, [200, 120, 160]);
    doc.layer_mut(dark).unwrap().props.blend = BlendMode::Multiply;
    let outer = doc.group_layers(&[inner, dark]).unwrap();
    let props = &mut doc.layer_mut(outer).unwrap().props;
    props.name = "Outer".into();
    (props.blend, props.opacity) = (BlendMode::Normal, 0.75);
    doc
}

pub fn blends() -> Document {
    let mut doc = paper();
    let modes = BlendMode::ALL.into_iter();
    for (i, mode) in modes.filter(|m| *m != BlendMode::PassThrough).enumerate() {
        let i = i as i32;
        let at = (40 + i % 9 * 65, 60 + i / 9 * 130);
        let id = disc(&mut doc, mode.label(), at, 30, [200, 130, 60]);
        doc.layer_mut(id).unwrap().props.blend = mode;
    }
    doc
}

pub fn masks() -> Document {
    let mut doc = paper();
    let ramp = disc(&mut doc, "Ramp", (170, 200), 150, [250, 250, 250]);
    let soft = disc(&mut doc, "Soft", (430, 200), 150, [20, 20, 20]);
    let mut plane = Plane::new(255);
    let wide = IRect::new(0, 0, SIZE.0, SIZE.1);
    let values: Vec<u8> = (0..wide.area() as i32)
        .map(|i| (i / SIZE.0 * 255 / SIZE.1) as u8)
        .collect();
    plane.write_rect(wide, &values);
    doc.layer_mut(ramp).unwrap().mask = Some(plane);
    let mut hole = Plane::new(255);
    let rect = IRect::new(380, 150, 100, 100);
    hole.write_rect(rect, &vec![0; rect.area()]);
    let layer = doc.layer_mut(soft).unwrap();
    layer.mask = Some(hole);
    (layer.props.mask_density, layer.props.mask_feather) = (0.8, 6.0);
    doc
}

pub fn vector_masks() -> Document {
    let mut doc = paper();
    let id = disc(&mut doc, "Cut", (300, 200), 180, [240, 240, 240]);
    let mut hole = outline(&[(260.0, 160.0), (340.0, 160.0), (300.0, 260.0)]);
    hole.op = Some(CombineOp::Subtract);
    let path = PenPath {
        subpaths: vec![
            outline(&[(150.0, 60.0), (450.0, 90.0), (300.0, 360.0)]),
            hole,
        ],
        ..PenPath::default()
    };
    let layer = doc.layer_mut(id).unwrap();
    layer.props.vector_mask = Some(Box::<VectorMask>::default());
    layer.set_vector_mask_path(path.clone());
    doc.paths.push(PenPath {
        name: "Outline".into(),
        ..path
    });
    doc
}

pub fn smart() -> Document {
    let mut doc = paper();
    let id = disc(&mut doc, "Smart", (300, 200), 120, [255, 90, 0]);
    assert!(doc.convert_to_smart(id));
    doc.add_smart_filter(id, Filter::GaussianBlur { radius: 9.0 });
    let mut mask = Plane::new(255);
    let left = IRect::new(0, 0, 300, 400);
    mask.write_rect(left, &vec![0; left.area()]);
    doc.edit_smart(id, |s| s.filter_mask.plane = Some(mask));
    doc
}
