//! The frames of an animation and the pages of a TIFF, as pictures.

use std::io::Cursor;

use image::codecs::gif::GifDecoder;
use image::codecs::webp::WebPDecoder;
use image::{AnimationDecoder, Frames};
use tiff::ColorType;
use tiff::decoder::{Decoder, DecodingResult};

use super::IoError;
use super::layered::{Picture, Samples};
use crate::doc::MAX_EDGE;

use crate::doc::MAX_FRAMES;
/// Memory all frames of one file may use together, as 8-bit pixels.
const MAX_BYTES: u64 = 2 << 30;

/// An animation read from a file.
pub struct Animation {
    pub pictures: Vec<Picture>,
    /// How often it plays, or `None` for ever.
    pub loops: Option<u32>,
    pub notes: Vec<String>,
}

/// Every frame of a GIF, already combined with what the earlier frames left
/// behind, so each one is the whole picture.
pub fn gif(bytes: &[u8]) -> Result<Animation, IoError> {
    let decoder = GifDecoder::new(Cursor::new(bytes))?;
    // A GIF holds the repeats after the first play; the timeline counts plays.
    let loops = loops(decoder.loop_count()).map(|n| n.saturating_add(1));
    collect(decoder.into_frames(), loops)
}

/// Every frame of an animated WebP, or `None` for a still picture.
pub fn webp(bytes: &[u8]) -> Result<Option<Animation>, IoError> {
    let decoder = WebPDecoder::new(Cursor::new(bytes))?;
    if !decoder.has_animation() {
        return Ok(None);
    }
    let loops = loops(decoder.loop_count());
    collect(decoder.into_frames(), loops).map(Some)
}

fn loops(count: image::metadata::LoopCount) -> Option<u32> {
    match count {
        image::metadata::LoopCount::Finite(n) => Some(n.get()),
        image::metadata::LoopCount::Infinite => None,
    }
}

fn collect(frames: Frames<'_>, loops: Option<u32>) -> Result<Animation, IoError> {
    let mut pictures = Vec::new();
    let mut notes = Vec::new();
    let mut bytes = 0u64;
    for (n, frame) in frames.enumerate() {
        let frame = frame?;
        let (num, den) = frame.delay().numer_denom_ms();
        let delay_ms = (num / den.max(1)).max(1);
        let image = frame.into_buffer();
        let (w, h) = image.dimensions();
        bytes += u64::from(w) * u64::from(h) * 4;
        if n >= MAX_FRAMES || bytes > MAX_BYTES {
            notes.push(format!(
                "Only the first {n} frames of the animation were imported; the rest would not fit."
            ));
            break;
        }
        pictures.push(Picture {
            name: format!("Frame {}", n + 1),
            width: w,
            height: h,
            samples: Samples::Eight(image.into_raw()),
            at: (0, 0),
            delay_ms,
        });
    }
    Ok(Animation {
        pictures,
        loops,
        notes,
    })
}

/// The pages of a TIFF after the first, with notes about pages that could not
/// be read. Pages are named "Page 2" and so on.
pub fn tiff_pages(bytes: &[u8]) -> (Vec<Picture>, Vec<String>) {
    let mut pictures = Vec::new();
    let mut notes = Vec::new();
    let Ok(mut decoder) = Decoder::new(Cursor::new(bytes)) else {
        return (pictures, notes);
    };
    let mut total = 0u64;
    let mut page = 1;
    while decoder.more_images() {
        page += 1;
        if decoder.next_image().is_err() {
            notes.push(format!("Page {page} of the TIFF could not be read."));
            break;
        }
        match read_page(&mut decoder, page) {
            Ok(picture) => {
                total += u64::from(picture.width) * u64::from(picture.height) * 4;
                if total > MAX_BYTES || pictures.len() >= MAX_FRAMES {
                    notes.push(format!("Pages from {page} on were left out; too large."));
                    break;
                }
                pictures.push(picture);
            }
            Err(why) => notes.push(format!("Page {page} of the TIFF was left out: {why}.")),
        }
    }
    (pictures, notes)
}

fn read_page(decoder: &mut Decoder<Cursor<&[u8]>>, page: usize) -> Result<Picture, String> {
    let (w, h) = decoder.dimensions().map_err(|e| e.to_string())?;
    if w > MAX_EDGE || h > MAX_EDGE {
        return Err(format!("it is {w}×{h}, larger than {MAX_EDGE}"));
    }
    let color = decoder.colortype().map_err(|e| e.to_string())?;
    let data = decoder.read_image().map_err(|e| e.to_string())?;
    let samples = match (color, data) {
        (ColorType::Gray(8), DecodingResult::U8(d)) => {
            Samples::Eight(expand(&d, 1, |s| [s[0], s[0], s[0], 255]))
        }
        (ColorType::GrayA(8), DecodingResult::U8(d)) => {
            Samples::Eight(expand(&d, 2, |s| [s[0], s[0], s[0], s[1]]))
        }
        (ColorType::RGB(8), DecodingResult::U8(d)) => {
            Samples::Eight(expand(&d, 3, |s| [s[0], s[1], s[2], 255]))
        }
        (ColorType::RGBA(8), DecodingResult::U8(d)) => Samples::Eight(d),
        (ColorType::Gray(16), DecodingResult::U16(d)) => {
            Samples::Sixteen(expand(&d, 1, |s| [s[0], s[0], s[0], u16::MAX]))
        }
        (ColorType::GrayA(16), DecodingResult::U16(d)) => {
            Samples::Sixteen(expand(&d, 2, |s| [s[0], s[0], s[0], s[1]]))
        }
        (ColorType::RGB(16), DecodingResult::U16(d)) => {
            Samples::Sixteen(expand(&d, 3, |s| [s[0], s[1], s[2], u16::MAX]))
        }
        (ColorType::RGBA(16), DecodingResult::U16(d)) => Samples::Sixteen(d),
        (other, _) => return Err(format!("{other:?} pages are not supported")),
    };
    Ok(Picture {
        name: format!("Page {page}"),
        width: w,
        height: h,
        samples,
        at: (0, 0),
        delay_ms: 0,
    })
}

/// Turns pixels of `n` samples into pixels of four.
fn expand<T: Copy>(data: &[T], n: usize, make: impl Fn(&[T]) -> [T; 4]) -> Vec<T> {
    data.chunks_exact(n).flat_map(make).collect()
}
