//! A single layer.

use serde::{Deserialize, Serialize};

use super::advanced::Advanced;
use super::artboard::Artboard;
use super::effects::LayerEffects;
use super::locks::Locks;
use super::shape_spec::ShapeSpec;
use super::sheet_ink::SheetInk;
use super::smart::SmartSpec;
use super::spec::TextSpec;
use super::vector_mask::VectorMask;
use crate::adjust::Adjustment;
use crate::blend::BlendMode;
use crate::color::{Rgba8, from_f32, to_f32};
use crate::depth::Px;
use crate::fill::Fill;
use crate::geom::IRect;
use crate::tile::{InkPx, Pixels, Plane};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct LayerId(pub u64);

/// What a layer is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum LayerKind {
    Raster,
    /// A folder of layers, bottom first.
    Group {
        children: Vec<LayerId>,
        expanded: bool,
    },
    Text(Box<TextSpec>),
    Shape(Box<ShapeSpec>),
    /// Changes the colours of everything below it.
    Adjustment(Box<Adjustment>),
    /// A colour, gradient or pattern across the whole canvas. It has no pixels
    /// of its own; they are worked out when drawing, so it follows the canvas.
    Fill(Box<Fill>),
    /// Pixels drawn from a kept original, so changing size and filters can be
    /// redone. The layer's own pixels are the latest rendering.
    Smart(Box<SmartSpec>),
}

fn full_density() -> f32 {
    1.0
}

/// Everything about a layer except its pixels.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LayerProps {
    pub name: String,
    pub visible: bool,
    /// 0.0 transparent to 1.0 opaque.
    pub opacity: f32,
    pub blend: BlendMode,
    /// Position of pixel (0, 0) of the pixel plane on the canvas.
    pub offset: (i32, i32),
    pub kind: LayerKind,
    /// Shown only where the layer below it has pixels.
    #[serde(default)]
    pub clipped: bool,
    #[serde(default)]
    pub mask_disabled: bool,
    /// How much of the mask applies, 0.0 (none) to 1.0 (all of it).
    #[serde(default = "full_density")]
    pub mask_density: f32,
    /// Blurs the mask's edge by this many pixels when drawing. The mask's own
    /// pixels are not changed.
    #[serde(default)]
    pub mask_feather: f32,
    /// The mask stays where it is when the layer is moved.
    #[serde(default)]
    pub mask_unlinked: bool,
    /// A path that hides what lies outside it. See `doc::vector_mask`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vector_mask: Option<Box<VectorMask>>,
    #[serde(default)]
    pub effects: LayerEffects,
    /// Fill opacity, Blend If, knockout and channel blending.
    #[serde(default)]
    pub advanced: Advanced,
    #[serde(default)]
    pub locks: Locks,
    /// Layers with the same non-zero number move together. 0 means unlinked.
    #[serde(default)]
    pub link: u32,
    /// Colour label, 0 (none) to 7. See `locks::LABEL_NAMES`.
    #[serde(default)]
    pub label: u8,
    /// A group that is an artboard: a page of its own on the canvas.
    #[serde(default)]
    pub artboard: Option<Artboard>,
    /// The locked, opaque layer at the bottom. See `doc::background`.
    #[serde(default)]
    pub background: bool,
    /// In a Multichannel picture, where layers are channels: what it prints
    /// with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ink: Option<SheetInk>,
}

#[derive(Clone, Debug)]
pub struct Layer {
    pub id: LayerId,
    pub props: LayerProps,
    /// Pixels in layer-local coordinates.
    pub pixels: Pixels,
    /// Coverage that hides parts of the layer. See `doc::mask`.
    pub mask: Option<Plane<u8>>,
}

impl Layer {
    pub fn new(id: LayerId, name: impl Into<String>, kind: LayerKind) -> Self {
        let blend = match kind {
            LayerKind::Group { .. } => BlendMode::PassThrough,
            _ => BlendMode::Normal,
        };
        Self {
            id,
            props: LayerProps {
                name: name.into(),
                visible: true,
                opacity: 1.0,
                blend,
                offset: (0, 0),
                kind,
                clipped: false,
                mask_disabled: false,
                mask_density: 1.0,
                mask_feather: 0.0,
                mask_unlinked: false,
                vector_mask: None,
                effects: LayerEffects::default(),
                advanced: Advanced::default(),
                locks: Locks::default(),
                link: 0,
                label: 0,
                artboard: None,
                background: false,
                ink: None,
            },
            pixels: Pixels::default(),
            mask: None,
        }
    }

    pub fn raster(id: LayerId, name: impl Into<String>) -> Self {
        Self::new(id, name, LayerKind::Raster)
    }

    pub fn is_group(&self) -> bool {
        matches!(self.props.kind, LayerKind::Group { .. })
    }

    pub fn children(&self) -> &[LayerId] {
        match &self.props.kind {
            LayerKind::Group { children, .. } => children,
            _ => &[],
        }
    }

    /// Copies canvas-space `rect` of this layer's pixels.
    pub fn read_canvas(&self, rect: IRect) -> Vec<Px> {
        let (dx, dy) = self.props.offset;
        self.pixels.read_rect(rect.translate(-dx, -dy))
    }

    /// `read_canvas` with all numbers of the pixels, also in a CMYK picture:
    /// five, of which the last is the black there and of no meaning elsewhere.
    pub fn read_whole(&self, rect: IRect) -> Vec<InkPx> {
        let (dx, dy) = self.props.offset;
        self.pixels.read_inks(rect.translate(-dx, -dy))
    }

    pub fn write_whole(&mut self, rect: IRect, data: &[InkPx]) {
        let (dx, dy) = self.props.offset;
        self.pixels.write_inks(rect.translate(-dx, -dy), data);
    }

    /// Writes pixels at canvas-space `rect`.
    pub fn write_canvas(&mut self, rect: IRect, data: &[Px]) {
        let (dx, dy) = self.props.offset;
        self.pixels.write_rect(rect.translate(-dx, -dy), data);
    }

    /// Canvas-space `rect` as 8-bit pixels (rounded, clamped to 0..1).
    pub fn read_canvas8(&self, rect: IRect) -> Vec<Rgba8> {
        self.read_canvas(rect).into_iter().map(from_f32).collect()
    }

    /// Writes 8-bit pixels at canvas-space `rect`.
    pub fn write_canvas8(&mut self, rect: IRect, data: &[Rgba8]) {
        let px: Vec<Px> = data.iter().map(|&p| to_f32(p)).collect();
        self.write_canvas(rect, &px);
    }

    /// One pixel in canvas coordinates, as 8-bit.
    pub fn pixel8(&self, x: i32, y: i32) -> Rgba8 {
        let (dx, dy) = self.props.offset;
        from_f32(self.pixels.get(x - dx, y - dy))
    }

    /// Writes pixels produced by a painting tool. With the transparency lock
    /// on, colours change but coverage stays exactly as it was.
    pub fn write_painted(&mut self, rect: IRect, data: &[Px]) {
        if !self.locks().transparency {
            return self.write_canvas(rect, data);
        }
        let kept: Vec<Px> = self
            .read_canvas(rect)
            .iter()
            .zip(data)
            .map(|(old, new)| match old[3] {
                a if a <= 0.0 => *old,
                a => [new[0], new[1], new[2], a],
            })
            .collect();
        self.write_canvas(rect, &kept);
    }

    /// Memory held by this layer's stored tiles (pixels and mask), in bytes.
    /// Saved files are smaller, since tiles are compressed.
    pub fn stored_bytes(&self) -> usize {
        let tile = (crate::tile::TILE * crate::tile::TILE) as usize;
        self.pixels.stored_bytes() + self.mask.as_ref().map_or(0, |m| m.tile_count() * tile)
    }

    /// Tight canvas-space bounds of visible pixels.
    pub fn pixel_bounds(&self) -> IRect {
        let (dx, dy) = self.props.offset;
        self.pixels.alpha_bounds().translate(dx, dy)
    }
}
