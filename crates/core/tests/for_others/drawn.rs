//! What is drawn from settings: type, shapes, fills, adjustments and styles.

use photogon_core::adjust::{Adjustment, LevelsChannel};
use photogon_core::doc::{
    Bevel, CharStyle, ColorOverlay, Glow, GradientOverlay, LayerEffects, Outline, Satin, Shadow,
    ShapeKind, ShapeSpec, StrokeStyle, TextSpec, TextWarp, WarpStyle,
};
use photogon_core::fill::{ColorRamp, Fill, GradientFill};
use photogon_core::text::FontLibrary;
use photogon_core::transform::refresh;
use photogon_core::{Document, Layer, LayerId, LayerKind};

use super::pictures::{disc, paper};

fn put(doc: &mut Document, name: &str, kind: LayerKind) -> LayerId {
    let layer = Layer::new(doc.allocate_id(), name, kind);
    doc.insert_top(layer)
}

fn fonts() -> FontLibrary {
    let regular = include_bytes!("../fixtures/fonts/Outfit-Regular.ttf");
    let bold = include_bytes!("../fixtures/fonts/Outfit-Bold.ttf");
    FontLibrary::new(vec![regular.to_vec(), bold.to_vec()])
}

fn words(text: &str, size: f32, at: (f64, f64)) -> TextSpec {
    TextSpec {
        text: text.into(),
        family: "Outfit".into(),
        size,
        color: [255, 255, 255, 255],
        transform: [1.0, 0.0, 0.0, 1.0, at.0, at.1],
        ..TextSpec::default()
    }
}

fn typed(specs: Vec<(&str, TextSpec)>) -> Document {
    let (mut doc, mut fonts) = (paper(), fonts());
    for (name, spec) in specs {
        let id = put(&mut doc, name, LayerKind::Text(Box::new(spec)));
        refresh(&mut doc, id, &mut fonts);
    }
    doc
}

pub fn point_type() -> Document {
    let mut styled = words("Two styles\nand two lines", 44.0, (40.0, 90.0));
    let red = CharStyle {
        bold: Some(true),
        color: Some([200, 0, 0, 255]),
        ..CharStyle::default()
    };
    styled.style_range(4..10, &red);
    let mut bent = words("Bent words", 54.0, (120.0, 320.0));
    bent.warp = Some(TextWarp::new(WarpStyle::Arc));
    typed(vec![("Styles", styled), ("Bent", bent)])
}

pub fn box_type() -> Document {
    let text = "Type in a box breaks where the box ends, and starts over on the next line until it is all there.";
    let mut boxed = words(text, 30.0, (80.0, 90.0));
    (boxed.box_width, boxed.box_span) = (Some(420.0), Some([-30.0, 240.0]));
    typed(vec![("Box", boxed)])
}

pub fn shapes() -> Document {
    let mut doc = paper();
    let all = [
        (
            "Rectangle",
            ShapeKind::Rectangle { radius: 18.0 },
            (40, 60),
            (200.0, 120.0),
        ),
        ("Ellipse", ShapeKind::Ellipse, (300, 90), (240.0, 200.0)),
    ];
    for (name, kind, at, (width, height)) in all {
        let spec = ShapeSpec {
            kind,
            width,
            height,
            fill: Some([255, 240, 200, 255]),
            stroke: Some(StrokeStyle::solid([90, 20, 120, 255], 8.0)),
            ..ShapeSpec::default()
        };
        let id = put(&mut doc, name, LayerKind::Shape(Box::new(spec)));
        doc.layer_mut(id).unwrap().props.offset = at;
        doc.redraw_shape(id);
    }
    doc
}

pub fn fills() -> Document {
    let mut doc = paper();
    let gradient = GradientFill {
        ramp: ColorRamp::two([255, 180, 0, 255], [60, 0, 120, 255]),
        angle: 30.0,
        ..GradientFill::default()
    };
    put(
        &mut doc,
        "Gradient",
        LayerKind::Fill(Box::new(Fill::Gradient(gradient))),
    );
    let solid = Fill::Solid([20, 160, 90, 255]);
    let id = put(&mut doc, "Solid", LayerKind::Fill(Box::new(solid)));
    doc.layer_mut(id).unwrap().props.opacity = 0.3;
    doc
}

pub fn adjustments() -> Document {
    let mut doc = paper();
    disc(&mut doc, "Disc", (300, 200), 130, [180, 90, 60]);
    let mut levels = <[LevelsChannel; 5]>::default();
    (levels[0].black, levels[0].white, levels[0].gamma) = (20, 230, 1.2);
    let hue = Adjustment::HueSaturation {
        hue: 25,
        saturation: -20,
        lightness: 5,
        colorize: false,
        ranges: None,
        limits: None,
    };
    let bright = Adjustment::BrightnessContrast {
        brightness: 10,
        contrast: 15,
        legacy: false,
    };
    for (name, a) in [
        ("Levels", Adjustment::Levels(levels)),
        ("Hue", hue),
        ("Bright", bright),
        ("Posterize", Adjustment::Posterize { levels: 6 }),
    ] {
        put(&mut doc, name, LayerKind::Adjustment(Box::new(a)));
    }
    doc
}

pub fn styles() -> Document {
    let mut doc = paper();
    let shadow = LayerEffects {
        drop_shadow: vec![Shadow::default()],
        stroke: vec![Outline::default()],
        color_overlay: vec![ColorOverlay::default()],
        ..LayerEffects::default()
    };
    let deep = LayerEffects {
        bevel: Some(Bevel::default()),
        satin: Some(Satin::default()),
        inner_shadow: vec![Shadow::inner()],
        outer_glow: Some(Glow::default()),
        inner_glow: Some(Glow::inner()),
        gradient_overlay: vec![GradientOverlay::default()],
        ..LayerEffects::default()
    };
    for (name, x, fx) in [("Shadowed", 160, shadow), ("Raised", 440, deep)] {
        let id = disc(&mut doc, name, (x, 200), 100, [230, 230, 230]);
        doc.layer_mut(id).unwrap().props.effects = fx;
    }
    doc
}
