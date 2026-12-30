//! Tile blobs inside the project zip.

use std::borrow::Cow;
use std::io::{Read, Seek, Write};

use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::depth::Depth;
use crate::io::IoError;
use crate::tile::{Make, Pixels, Plane, Sheet, TILE_AREA, Texel, Tile, TileCoord};

/// Pixel types that can be stored as raw (little-endian) bytes.
pub trait Raw: Texel {
    const SIZE: usize;
    fn bytes(pixels: &[Self]) -> Cow<'_, [u8]>;
    fn pixels(bytes: &[u8]) -> Vec<Self>;
}

impl Raw for u8 {
    const SIZE: usize = 1;
    fn bytes(pixels: &[Self]) -> Cow<'_, [u8]> {
        Cow::Borrowed(pixels)
    }
    fn pixels(bytes: &[u8]) -> Vec<Self> {
        bytes.to_vec()
    }
}

macro_rules! raw_bytes {
    ($n:expr) => {
        impl Raw for [u8; $n] {
            const SIZE: usize = $n;
            fn bytes(pixels: &[Self]) -> Cow<'_, [u8]> {
                Cow::Borrowed(pixels.as_flattened())
            }
            fn pixels(bytes: &[u8]) -> Vec<Self> {
                bytes.as_chunks::<$n>().0.to_vec()
            }
        }

        impl Raw for [u16; $n] {
            const SIZE: usize = 2 * $n;
            fn bytes(pixels: &[Self]) -> Cow<'_, [u8]> {
                u16::bytes(pixels.as_flattened()).into_owned().into()
            }
            fn pixels(bytes: &[u8]) -> Vec<Self> {
                u16::pixels(bytes).as_chunks::<$n>().0.to_vec()
            }
        }
    };
}

raw_bytes!(4);
raw_bytes!(5);

impl Raw for u16 {
    const SIZE: usize = 2;
    fn bytes(pixels: &[Self]) -> Cow<'_, [u8]> {
        Cow::Owned(pixels.iter().flat_map(|v| v.to_le_bytes()).collect())
    }
    fn pixels(bytes: &[u8]) -> Vec<Self> {
        let (chunks, _) = bytes.as_chunks::<2>();
        chunks.iter().map(|c| u16::from_le_bytes(*c)).collect()
    }
}

impl Raw for [f32; 4] {
    const SIZE: usize = 16;
    fn bytes(pixels: &[Self]) -> Cow<'_, [u8]> {
        Cow::Owned(
            pixels
                .as_flattened()
                .iter()
                .flat_map(|v| v.to_le_bytes())
                .collect(),
        )
    }
    fn pixels(bytes: &[u8]) -> Vec<Self> {
        let (chunks, _) = bytes.as_chunks::<4>();
        let values: Vec<f32> = chunks.iter().map(|c| f32::from_le_bytes(*c)).collect();
        values.as_chunks::<4>().0.to_vec()
    }
}

fn four() -> u8 {
    4
}

fn is_four(v: &u8) -> bool {
    *v == 4
}

#[derive(Serialize, Deserialize)]
pub struct PlaneInfo {
    /// Bits per channel of colour planes. Masks and selections are 8-bit.
    #[serde(default)]
    depth: Depth,
    /// Numbers per pixel of color planes: 5 in CMYK pictures, 1 in
    /// Multichannel ones.
    #[serde(default = "four", skip_serializing_if = "is_four")]
    channels: u8,
    fill: Vec<u8>,
    tiles: Vec<(i32, i32)>,
}

fn name(layer: u64, kind: &str, x: i32, y: i32) -> String {
    format!("tiles/{layer}/{kind}/{x}_{y}")
}

pub fn write<P: Raw, W: Write + Seek>(
    zip: &mut ZipWriter<W>,
    options: SimpleFileOptions,
    layer: u64,
    kind: &str,
    plane: &Plane<P>,
) -> Result<PlaneInfo, IoError> {
    let mut coords: Vec<TileCoord> = plane.coords().collect();
    coords.sort_unstable();
    for c in &coords {
        if let Some(tile) = plane.tile(*c) {
            zip.start_file(name(layer, kind, c.x, c.y), options)?;
            zip.write_all(&P::bytes(tile))?;
        }
    }
    Ok(PlaneInfo {
        depth: Depth::Eight,
        channels: 4,
        fill: P::bytes(&[plane.fill()]).to_vec(),
        tiles: coords.iter().map(|c| (c.x, c.y)).collect(),
    })
}

pub fn read<P: Raw, R: Read + Seek>(
    zip: &mut ZipArchive<R>,
    layer: u64,
    kind: &str,
    info: &PlaneInfo,
) -> Result<Plane<P>, IoError> {
    let damaged = || IoError::Unsupported("a tile in the project file is damaged".into());
    let fill = P::pixels(&info.fill).first().copied().ok_or_else(damaged)?;
    let mut plane = Plane::new(fill);
    let expected = TILE_AREA * P::SIZE;
    for &(x, y) in &info.tiles {
        let mut data = Vec::with_capacity(expected);
        zip.by_name(&name(layer, kind, x, y))?
            .take(expected as u64 + 1)
            .read_to_end(&mut data)?;
        if data.len() != expected {
            return Err(damaged());
        }
        plane.put_tile(TileCoord { x, y }, Some(Tile::new(P::pixels(&data))));
    }
    Ok(plane)
}

/// Writes a layer's colour planes at their own depth.
pub fn write_pixels<W: Write + Seek>(
    zip: &mut ZipWriter<W>,
    options: SimpleFileOptions,
    layer: u64,
    pixels: &Pixels,
) -> Result<PlaneInfo, IoError> {
    let mut info = match pixels {
        Pixels::U8(p) => write(zip, options, layer, "p", p)?,
        Pixels::U16(p) => write(zip, options, layer, "p", p)?,
        Pixels::F32(p) => write(zip, options, layer, "p", p)?,
        Pixels::C8(p, _) => write(zip, options, layer, "p", p)?,
        Pixels::C16(p, _) => write(zip, options, layer, "p", p)?,
        Pixels::S8(p) => write(zip, options, layer, "p", p)?,
        Pixels::S16(p) => write(zip, options, layer, "p", p)?,
    };
    info.channels = match pixels.store().make {
        Make::Colors => 4,
        Make::Inks => 5,
        Make::Sheet => 1,
    };
    info.depth = pixels.depth();
    Ok(info)
}

pub fn read_pixels<R: Read + Seek>(
    zip: &mut ZipArchive<R>,
    layer: u64,
    info: &PlaneInfo,
) -> Result<Pixels, IoError> {
    let deep = info.depth != Depth::Eight;
    Ok(match (info.channels, info.depth) {
        (5, _) if deep => Pixels::C16(read(zip, layer, "p", info)?, Sheet::Colors),
        (5, _) => Pixels::C8(read(zip, layer, "p", info)?, Sheet::Colors),
        (1, _) if deep => Pixels::S16(read(zip, layer, "p", info)?),
        (1, _) => Pixels::S8(read(zip, layer, "p", info)?),
        (_, Depth::Eight) => Pixels::U8(read(zip, layer, "p", info)?),
        (_, Depth::Sixteen) => Pixels::U16(read(zip, layer, "p", info)?),
        (_, Depth::Float) => Pixels::F32(read(zip, layer, "p", info)?),
    })
}
