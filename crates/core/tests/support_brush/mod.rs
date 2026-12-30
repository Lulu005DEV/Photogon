//! Shared helpers for the brush tests.
#![allow(dead_code, clippy::unwrap_used)]

use photogon_core::color::{BLACK, WHITE};
use photogon_core::composite::flatten;
use photogon_core::paint::{BrushImages, BrushSettings, Stroke, StrokeKit, StrokeMode};
use photogon_core::{Document, LayerId};

pub const W: i32 = 120;
pub const H: i32 = 80;

/// A white page.
pub fn page() -> (Document, LayerId) {
    let doc = Document::new(W as u32, H as u32, Some(WHITE));
    let id = doc.active.unwrap();
    (doc, id)
}

/// A page with a transparent layer to paint on.
pub fn clear_page() -> (Document, LayerId) {
    let mut doc = Document::new(W as u32, H as u32, None);
    let layer = photogon_core::Layer::raster(doc.allocate_id(), "Paint");
    let id = doc.insert_top(layer);
    doc.active = Some(id);
    (doc, id)
}

pub fn pixel(doc: &Document, x: i32, y: i32) -> [u8; 4] {
    flatten(doc)[(y * doc.width as i32 + x) as usize]
}

/// How dark a white page is at a point (0 untouched, 255 black).
pub fn darkness(doc: &Document, x: i32, y: i32) -> u8 {
    255 - pixel(doc, x, y)[0]
}

pub fn brush(size: f32) -> BrushSettings {
    BrushSettings {
        size,
        hardness: 1.0,
        ..BrushSettings::default()
    }
}

/// Paints black along `points` with one stroke.
pub fn draw(doc: &mut Document, id: LayerId, brush: BrushSettings, points: &[(f32, f32)]) {
    draw_with(
        doc,
        id,
        brush,
        StrokeKit::default(),
        StrokeMode::Paint(BLACK),
        points,
    );
}

pub fn draw_with(
    doc: &mut Document,
    id: LayerId,
    brush: BrushSettings,
    kit: StrokeKit,
    mode: StrokeMode,
    points: &[(f32, f32)],
) {
    let mut stroke = Stroke::begin_with(doc, id, mode, brush, kit, points[0]).unwrap();
    for p in &points[1..] {
        stroke.line_to(doc, *p);
    }
    stroke.finish(doc);
}

pub fn kit(images: BrushImages) -> StrokeKit {
    StrokeKit {
        images,
        ..StrokeKit::default()
    }
}

/// Counts pixels on the white page that are darker than `level`.
pub fn dark_pixels(doc: &Document, level: u8) -> usize {
    flatten(doc).iter().filter(|p| 255 - p[0] > level).count()
}

/// The bounding box of every pixel darker than 20 (x0, y0, x1, y1).
pub fn extent(doc: &Document) -> (i32, i32, i32, i32) {
    let flat = flatten(doc);
    let (mut x0, mut y0, mut x1, mut y1) = (W, H, -1, -1);
    for (i, p) in flat.iter().enumerate() {
        if 255 - p[0] > 20 {
            let (x, y) = (i as i32 % W, i as i32 / W);
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
    }
    (x0, y0, x1, y1)
}

/// The tallest spread (top, bottom) of dark pixels between two columns.
pub fn band(doc: &Document, from: i32, to: i32) -> (i32, i32) {
    let flat = flatten(doc);
    let (mut top, mut bottom) = (H, -1);
    for (i, p) in flat.iter().enumerate() {
        let (x, y) = (i as i32 % W, i as i32 / W);
        if x >= from && x <= to && 255 - p[0] > 20 {
            top = top.min(y);
            bottom = bottom.max(y);
        }
    }
    (top, bottom)
}
