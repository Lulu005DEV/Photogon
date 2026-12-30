//! One layer's record and its channels.

use super::super::raw;
use super::Block;
use super::common::{blend_if, drawn};
use super::modes::letters;
use super::out::Out;
use super::pack::{Bits, channel};
use crate::blend::BlendMode;
use crate::doc::Layer;
use crate::geom::IRect;
use crate::tile::{InkPx, Pixels, Plane};
use crate::transfer::decode_pixel;

/// How the pixels of a file are written.
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub bits: Bits,
    /// The file's color mode, by the number it has there.
    pub mode: u16,
    pub wide: bool,
    /// The layers hold linear light already.
    pub light: bool,
}

/// A record and the data of its channels, ready to be put into the file.
pub struct Made {
    pub record: Vec<u8>,
    pub data: Vec<Vec<u8>>,
}

fn four(out: &mut Out, r: IRect) {
    [r.y, r.x, r.bottom(), r.right()]
        .into_iter()
        .for_each(|v| out.i32(v));
}

impl Shape {
    /// One channel for the color, not three.
    pub fn gray(self) -> bool {
        self.mode == raw::GRAY
    }

    /// How many channels make up a color.
    pub fn colors(self) -> usize {
        match self.mode {
            raw::GRAY => 1,
            raw::CMYK => 4,
            // Its channels are no layers.
            raw::MULTICHANNEL => 0,
            _ => 3,
        }
    }

    /// The number a file has for channel `i` of a pixel's color.
    pub fn number(self, p: &InkPx, i: usize) -> f32 {
        match (self.mode, i) {
            (raw::CMYK, 3) => p[4],
            // With 16 bits a and b have their zero at half of the range.
            (raw::LAB, 1 | 2) if self.bits == Bits::Sixteen => p[i] * 255.0 / 256.0,
            _ => p[i],
        }
    }

    /// Transparency, then the colors, of `rect`.
    fn planes(self, pixels: &Pixels, rect: IRect, clear: bool) -> Vec<(i16, Vec<u8>)> {
        let ids = clear
            .then_some(-1)
            .into_iter()
            .chain(0..self.colors() as i16);
        let mut out: Vec<(i16, Vec<u8>)> = ids.map(|i| (i, Vec::new())).collect();
        for y in rect.y..rect.bottom() {
            let mut row = pixels.read_inks(IRect::new(rect.x, y, rect.w, 1));
            if self.bits == Bits::Float && !self.light {
                for p in &mut row {
                    let [r, g, b, a] = decode_pixel([p[0], p[1], p[2], p[3]]);
                    p[..4].copy_from_slice(&[r, g, b, a]);
                }
            }
            for (id, bytes) in &mut out {
                let value = |p: &InkPx| match usize::try_from(*id) {
                    Ok(i) => self.number(p, i),
                    Err(_) => p[3],
                };
                let values: Vec<f32> = row.iter().map(value).collect();
                self.bits.row(&values, bytes);
            }
        }
        let rows = rect.h.max(0) as usize;
        out.iter_mut()
            .for_each(|(_, b)| *b = channel(std::mem::take(b), rows, self.bits, self.wide));
        out
    }

    fn mask(self, plane: &Plane<u8>, rect: IRect) -> Vec<u8> {
        let values: Vec<f32> = plane
            .read_rect(rect)
            .iter()
            .map(|v| f32::from(*v) / 255.0)
            .collect();
        let mut bytes = Vec::new();
        self.bits.row(&values, &mut bytes);
        channel(bytes, rect.h.max(0) as usize, self.bits, self.wide)
    }
}

/// The mask's part of the record. `rect` is where the mask differs from its
/// edge.
fn mask_part(out: &mut Out, layer: &Layer, rect: IRect) {
    let p = &layer.props;
    let vector = p.vector_mask.as_ref();
    let vector = vector.filter(|v| v.density < 1.0 || v.feather > 0.0);
    let soft = layer.mask.is_some() && (p.mask_density < 1.0 || p.mask_feather > 0.0);
    if layer.mask.is_none() && vector.is_none() {
        out.u32(0);
        return;
    }
    out.section(false, 4, |out| {
        four(out, rect);
        out.u8(layer.mask.as_ref().map_or(0, Plane::fill));
        let off = u8::from(p.mask_disabled && layer.mask.is_some()) << 1;
        // Without a mask of its own the record only carries the settings of
        // the vector mask.
        let empty = u8::from(layer.mask.is_none()) << 3;
        let more = u8::from(soft || vector.is_some()) << 4;
        out.u8(off | empty | more);
        if more == 0 {
            return;
        }
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        out.u8(if soft { 3 } else { 0 } | if vector.is_some() { 12 } else { 0 });
        if soft {
            out.u8(byte(p.mask_density));
            out.f64(f64::from(p.mask_feather));
        }
        if let Some(v) = vector {
            out.u8(byte(v.density));
            out.f64(f64::from(v.feather));
        }
    });
}

fn name(out: &mut Out, text: &str) {
    out.pascal(text, 4);
}

fn blocks(out: &mut Out, all: &[Block]) {
    for (key, data) in all {
        out.put(b"8BIM");
        out.put(key);
        out.section(false, 2, |o| o.put(data));
    }
}

/// The record that ends a group. It comes first, below the group's layers.
pub fn group_end(shape: Shape, all: &[Block]) -> Made {
    let mut out = Out::default();
    four(&mut out, IRect::EMPTY);
    let data = channels(&mut out, shape, None);
    out.put(b"8BIMnorm");
    [255, 0, 24, 0].into_iter().for_each(|v| out.u8(v));
    out.section(false, 1, |out| {
        out.u32(0);
        out.section(false, 1, |o| {
            o.put(&blend_if(&crate::doc::BlendIf::default(), shape))
        });
        name(out, "</Layer group>");
        blocks(out, all);
    });
    Made {
        record: out.bytes,
        data,
    }
}

/// The channels of a layer by number, and its mask.
type Packed = (Vec<(i16, Vec<u8>)>, Option<Vec<u8>>);

/// The list of channels, and their data: those of `pixels`, or empty ones.
fn channels(out: &mut Out, shape: Shape, pixels: Option<Packed>) -> Vec<Vec<u8>> {
    let empty = || {
        (-1..shape.colors() as i16)
            .map(|i| (i, vec![0, 0]))
            .collect()
    };
    let (mut all, mask) = pixels.unwrap_or_else(|| (empty(), None));
    all.extend(mask.map(|m| (-2, m)));
    out.u16(all.len() as u16);
    for (id, data) in &all {
        out.i16(*id);
        out.length(data.len(), shape.wide);
    }
    all.into_iter().map(|c| c.1).collect()
}

/// A layer or the head of a group. `pixels` are in the layer's own
/// coordinates, `bounds` where they lie on the canvas.
pub fn layer(
    layer: &Layer,
    shape: Shape,
    pixels: Option<(&Pixels, IRect)>,
    mask_rect: IRect,
    all: &[Block],
) -> Made {
    let p = &layer.props;
    let (dx, dy) = p.offset;
    let mut out = Out::default();
    let rect = pixels.map_or(IRect::EMPTY, |p| p.1);
    four(&mut out, rect);
    let planes = match pixels {
        Some((px, rect)) if !rect.is_empty() => {
            shape.planes(px, rect.translate(-dx, -dy), !layer.is_background())
        }
        _ => (-1..shape.colors() as i16)
            .map(|i| (i, vec![0, 0]))
            .collect(),
    };
    let mask = layer
        .mask
        .as_ref()
        .map(|m| shape.mask(m, mask_rect.translate(-dx, -dy)));
    let data = channels(&mut out, shape, Some((planes, mask)));
    out.put(b"8BIM");
    // A group that lets its layers through says so in its own block.
    let blend = if p.blend == BlendMode::PassThrough {
        BlendMode::Normal
    } else {
        p.blend
    };
    out.put(letters(blend));
    out.u8((p.opacity.clamp(0.0, 1.0) * 255.0).round() as u8);
    out.u8(u8::from(p.clipped));
    let flags = 8
        | u8::from(p.locks.transparency)
        | u8::from(!p.visible) << 1
        | u8::from(drawn(&p.kind)) << 4;
    out.u8(flags);
    out.u8(0);
    out.section(false, 1, |out| {
        mask_part(out, layer, mask_rect);
        out.section(false, 1, |o| o.put(&blend_if(&p.advanced.blend_if, shape)));
        name(out, &p.name);
        blocks(out, all);
    });
    Made {
        record: out.bytes,
        data,
    }
}
