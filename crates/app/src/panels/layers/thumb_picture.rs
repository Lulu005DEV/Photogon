//! Drawing a small picture of a layer or a mask.

use egui::ColorImage;
use photogon_core::{IRect, Layer};

/// How a thumbnail is laid out: the part of the picture it shows (in canvas
/// coordinates) and the most room it has, in points.
pub(super) struct Frame {
    pub area: IRect,
    pub room: (f32, f32),
}

/// `sample` takes layer coordinates and the checkerboard shade behind them.
pub(super) fn render(
    layer: &Layer,
    frame: &Frame,
    sample: impl Fn(i32, i32, u32) -> [u8; 3],
) -> ColorImage {
    let area = frame.area;
    let (aw, ah) = (area.w as f32, area.h as f32);
    let scale = (frame.room.0 / aw).min(frame.room.1 / ah);
    // Rendered at twice the display size for crisp high-DPI screens.
    let w = ((aw * scale * 2.0).round() as usize).max(2);
    let h = ((ah * scale * 2.0).round() as usize).max(2);
    let (ox, oy) = layer.props.offset;
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let sx = area.x + ((x as f32 + 0.5) / w as f32 * aw) as i32 - ox;
            let sy = area.y + ((y as f32 + 0.5) / h as f32 * ah) as i32 - oy;
            let checker = if (x / 6 + y / 6) % 2 == 0 { 190 } else { 140 };
            rgba.extend(sample(sx, sy, checker));
            rgba.push(255);
        }
    }
    ColorImage::from_rgba_unmultiplied([w, h], &rgba)
}
