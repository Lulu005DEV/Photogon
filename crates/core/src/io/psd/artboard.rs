//! Artboards in PSD files, from the block that each of them has.

use ag_psd::psd::{Color, Layer as PsdLayer};

use crate::color::WHITE;
use crate::doc::{Artboard, Layer};

/// Photoshop's artboardBackgroundType values: 1 white, 2 black, 3 transparent,
/// 4 a colour.
const WHITE_BACK: f64 = 1.0;
const BLACK_BACK: f64 = 2.0;
const CLEAR_BACK: f64 = 3.0;
pub fn from_psd(source: &PsdLayer, layer: &mut Layer) {
    let Some(a) = &source.additional_info.artboard else {
        return;
    };
    let byte = |v: f64| v.round().clamp(0.0, 255.0) as u8;
    let background = match (a.background_type, &a.color) {
        (Some(t), _) if t == CLEAR_BACK => None,
        (Some(t), _) if t == BLACK_BACK => Some([0, 0, 0, 255]),
        (_, Some(Color::Rgb(c))) => Some([byte(c.r), byte(c.g), byte(c.b), 255]),
        (Some(t), _) if t == WHITE_BACK => Some(WHITE),
        _ => Some(WHITE),
    };
    let (w, h) = (a.rect.right - a.rect.left, a.rect.bottom - a.rect.top);
    if w >= 1.0 && h >= 1.0 && layer.is_group() {
        layer.props.artboard = Some(Artboard {
            x: a.rect.left as i32,
            y: a.rect.top as i32,
            w: w as u32,
            h: h as u32,
            background,
        });
        layer.props.blend = crate::blend::BlendMode::Normal;
    }
}
