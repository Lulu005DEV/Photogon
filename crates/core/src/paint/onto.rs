//! How healed pixels are laid onto the layer.

use serde::{Deserialize, Serialize};

use super::blend_with;
use crate::blend::{BlendMode, over};
use crate::depth::Px;
use crate::doc::{Document, Layer};
use crate::geom::IRect;

/// The Mode of the healing tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HealMode {
    Blend(BlendMode),
    /// Full strength wherever the brush touched, so the grain at a soft
    /// brush's edge is not averaged away.
    Replace,
}

impl Default for HealMode {
    fn default() -> Self {
        Self::Blend(BlendMode::Normal)
    }
}

impl HealMode {
    pub const ALL: [(Self, &'static str); 8] = [
        (Self::Blend(BlendMode::Normal), "Normal"),
        (Self::Replace, "Replace"),
        (Self::Blend(BlendMode::Multiply), "Multiply"),
        (Self::Blend(BlendMode::Screen), "Screen"),
        (Self::Blend(BlendMode::Darken), "Darken"),
        (Self::Blend(BlendMode::Lighten), "Lighten"),
        (Self::Blend(BlendMode::Color), "Color"),
        (Self::Blend(BlendMode::Luminosity), "Luminosity"),
    ];

    pub fn label(self) -> &'static str {
        Self::ALL.iter().find(|m| m.0 == self).map_or("", |m| m.1)
    }
}

#[derive(Clone, Copy)]
pub struct Onto<'a> {
    pub mode: HealMode,
    pub opacity: f32,
    /// The picture to match tones with and take texture from, when that is
    /// more than the layer itself.
    pub seen: Option<&'a Document>,
}

impl Default for Onto<'_> {
    fn default() -> Self {
        Self::plain(1.0)
    }
}

impl<'a> Onto<'a> {
    /// Normal mode on the layer's own pixels.
    pub fn plain(opacity: f32) -> Self {
        Self {
            mode: HealMode::default(),
            opacity,
            seen: None,
        }
    }

    pub fn seeing(self, seen: Option<&'a Document>) -> Self {
        Self { seen, ..self }
    }

    /// How much of the healed pixel to use where the brush covered `cover`
    /// and the selection lets `weight` through (both 0 to 255).
    pub(super) fn amount(&self, cover: u8, weight: u8) -> f32 {
        let cover = match self.mode {
            HealMode::Replace if cover > 0 => 1.0,
            _ => f32::from(cover) / 255.0,
        };
        cover * f32::from(weight) / 255.0 * self.opacity
    }

    /// `new` laid over `old`.
    pub(super) fn lay(&self, old: Px, new: Px, amount: f32) -> Px {
        match self.mode {
            // Healing works in RGB, whatever the picture is in.
            HealMode::Blend(mode) => blend_with(old, new, amount, (mode, over)),
            HealMode::Replace => blend_with(old, new, amount, (BlendMode::Normal, over)),
        }
    }
}

/// Writes what of `rect` lies on the canvas, and says where that is.
pub(super) fn put_part(layer: &mut Layer, canvas: IRect, rect: IRect, pixels: &[Px]) -> IRect {
    let inside = rect.intersect(canvas);
    if inside.is_empty() {
        return IRect::EMPTY;
    }
    let row = |y: i32| {
        let from = ((y - rect.y) * rect.w + inside.x - rect.x) as usize;
        &pixels[from..from + inside.w as usize]
    };
    let rows = (inside.y..inside.y + inside.h).flat_map(row);
    let rows: Vec<Px> = rows.copied().collect();
    layer.write_painted(inside, &rows);
    inside
}
