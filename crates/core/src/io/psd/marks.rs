//! Layer locks and colour labels as Photoshop stores them.

use ag_psd::psd::{Layer as PsdLayer, LayerColor};

use crate::doc::{Layer, Locks};

const COLOURS: [LayerColor; 8] = [
    LayerColor::None,
    LayerColor::Red,
    LayerColor::Orange,
    LayerColor::Yellow,
    LayerColor::Green,
    LayerColor::Blue,
    LayerColor::Violet,
    LayerColor::Gray,
];

pub fn from_psd(source: &PsdLayer, layer: &mut Layer) {
    let info = &source.additional_info;
    if let Some(p) = &info.protected_info {
        layer.props.locks = Locks {
            transparency: p.transparency.unwrap_or(false),
            pixels: p.composite.unwrap_or(false),
            position: p.position.unwrap_or(false),
        };
    }
    if let Some(colour) = info.layer_color {
        let index = COLOURS.iter().position(|&c| c == colour).unwrap_or(0);
        layer.props.label = index as u8;
    }
}
