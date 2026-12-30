//! Layer effects as 0.1.0 drew them. The styles are written the way a 0.1.0
//! file stores them (one object per effect, none of the 0.2 fields), and the
//! numbers were taken from the code before the style engine was rebuilt. A
//! mismatch means an old file now looks different. The sums with soft edges
//! were taken again for 0.3.1, whose shadows and glows end at their size as
//! Photoshop's do: a shadow moved by a level, a glow by up to 13. They were
//! taken once more for 0.4.0, whose soft edges fall off as the ones measured
//! in files by Photoshop do.

#![allow(clippy::unwrap_used)]

use photogon_core::composite::render_display;
use photogon_core::doc::LayerEffects;
use photogon_core::{Document, IRect, Layer};

/// Effects as a 0.1.0 project file holds them.
fn legacy(json: &str) -> LayerEffects {
    serde_json::from_str(json).unwrap()
}

const SHADOW: &str = r#"{"drop_shadow":{"color":[10,20,30,255],"opacity":0.5,"angle":45.0,"distance":8.0,"size":6.0},"outer_glow":null,"stroke":null}"#;
const GLOW: &str = r#"{"drop_shadow":null,"outer_glow":{"color":[0,200,100,255],"opacity":0.75,"size":9.0},"stroke":null}"#;
const ALL_DEFAULT: &str = r#"{"drop_shadow":{"color":[0,0,0,255],"opacity":0.6,"angle":120.0,"distance":10.0,"size":12.0},"outer_glow":{"color":[255,226,150,255],"opacity":0.8,"size":16.0},"stroke":{"color":[0,0,0,255],"opacity":1.0,"size":3.0,"position":"Outside"}}"#;

fn stroke_json(position: &str) -> String {
    format!(
        r#"{{"drop_shadow":null,"outer_glow":null,"stroke":{{"color":[0,0,255,255],"opacity":0.8,"size":4.0,"position":"{position}"}}}}"#
    )
}

fn scene(effects: LayerEffects) -> Vec<[u8; 4]> {
    let mut doc = Document::new(80, 80, Some([255, 255, 255, 255]));
    let mut layer = Layer::raster(doc.allocate_id(), "Styled");
    let rect = IRect::new(25, 25, 30, 30);
    layer.write_canvas8(rect, &vec![[220, 40, 30, 255]; rect.area()]);
    layer.props.effects = effects;
    doc.insert_top(layer);
    render_display(&doc, doc.canvas())
}

fn sum(px: &[[u8; 4]]) -> u64 {
    px.iter().flatten().map(|&v| u64::from(v)).sum()
}

fn at(px: &[[u8; 4]], x: usize, y: usize) -> [u8; 4] {
    px[y * 80 + x]
}

#[test]
fn drop_shadow() {
    let px = scene(legacy(SHADOW));
    assert_eq!(sum(&px), GOLDEN_SHADOW.0);
    assert_eq!(at(&px, 22, 58), GOLDEN_SHADOW.1);
    assert_eq!(at(&px, 40, 58), GOLDEN_SHADOW.2);
}

#[test]
fn outer_glow() {
    let px = scene(legacy(GLOW));
    assert_eq!(sum(&px), GOLDEN_GLOW.0);
    assert_eq!(at(&px, 22, 40), GOLDEN_GLOW.1);
    assert_eq!(at(&px, 18, 40), GOLDEN_GLOW.2);
}

#[test]
fn strokes() {
    let mut seen = Vec::new();
    for position in ["Outside", "Inside", "Center"] {
        let px = scene(legacy(&stroke_json(position)));
        let probe = (sum(&px), at(&px, 23, 40), at(&px, 27, 40));
        seen.push(probe);
    }
    assert_eq!(seen, GOLDEN_STROKE);
}

#[test]
fn opacity_and_all_three_together() {
    let mut doc = Document::new(80, 80, Some([255, 255, 255, 255]));
    let mut layer = Layer::raster(doc.allocate_id(), "Styled");
    let rect = IRect::new(25, 25, 30, 30);
    layer.write_canvas8(rect, &vec![[220, 40, 30, 255]; rect.area()]);
    layer.props.opacity = 0.6;
    layer.props.effects = legacy(ALL_DEFAULT);
    doc.insert_top(layer);
    let px = render_display(&doc, doc.canvas());
    assert_eq!((sum(&px), at(&px, 40, 40)), GOLDEN_ALL);
}

type Probe = (u64, [u8; 4], [u8; 4]);
const GOLDEN_SHADOW: Probe = (5_986_254, [163, 167, 170, 255], [154, 158, 162, 255]);
const GOLDEN_GLOW: Probe = (5_982_688, [156, 234, 195, 255], [241, 252, 246, 255]);
const GOLDEN_STROKE: [Probe; 3] = [
    (5_885_772, [51, 51, 255, 255], [220, 40, 30, 255]),
    (6_088_852, [255, 255, 255, 255], [44, 8, 210, 255]),
    (5_991_900, [51, 51, 255, 255], [220, 40, 30, 255]),
];
const GOLDEN_ALL: (u64, [u8; 4]) = (6_002_395, [234, 126, 120, 255]);
