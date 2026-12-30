//! Animated GIF and animated WebP: every frame of the timeline, flattened.
//! A picture without a timeline is written as an animation of one frame.

use image::codecs::gif::{GifEncoder, Repeat};
use image::{Delay, Frame, RgbaImage};
use webp::{AnimEncoder, AnimFrame, WebPConfig};

use super::IoError;
use super::resize::resized;
use crate::color::Rgba8;
use crate::composite::flatten;
use crate::doc::{DEFAULT_DELAY_MS, Document};

/// GIF counts in 16 bits; WebP cannot be larger than this.
const GIF_SIDE: u32 = 65_535;
const WEBP_SIDE: u32 = 16_383;
/// Frames held in memory at once while a WebP is built.
const WEBP_BYTES: u64 = 1 << 30;

/// How the frames are told apart: each is the document as one timeline frame
/// shows it, or the document itself when there is no timeline.
fn shown(doc: &Document, frame: Option<usize>, size: (u32, u32)) -> Result<Vec<Rgba8>, IoError> {
    let one = match frame {
        Some(i) => doc
            .frame_document(i)
            .ok_or_else(|| IoError::Unsupported(format!("frame {} is missing", i + 1)))?,
        None => doc.clone(),
    };
    if (one.width, one.height) == size {
        Ok(flatten(&one))
    } else {
        Ok(flatten(&resized(
            &one,
            size.0,
            size.1,
            crate::transform::Method::Automatic,
        )?))
    }
}

/// The frames to write: the timeline's, or `None` once for a picture without.
fn plan(doc: &Document) -> (Vec<(Option<usize>, u32)>, Vec<String>) {
    let timeline = &doc.extras.timeline;
    if timeline.is_empty() {
        let note = "The picture has no animation frames, so the file holds one frame. \
                    Frames are made in the Timeline panel.";
        return (vec![(None, DEFAULT_DELAY_MS)], vec![note.to_owned()]);
    }
    let list = timeline
        .frames
        .iter()
        .enumerate()
        .map(|(i, f)| (Some(i), f.delay_ms))
        .collect();
    (list, Vec::new())
}

pub fn gif(doc: &Document, size: (u32, u32)) -> Result<(Vec<u8>, Vec<String>), IoError> {
    if size.0 > GIF_SIDE || size.1 > GIF_SIDE {
        return Err(IoError::Unsupported(format!(
            "GIF is limited to {GIF_SIDE} pixels per side"
        )));
    }
    let (frames, mut notes) = plan(doc);
    // The palette search samples every n-th pixel; big pictures take a coarser
    // search so that saving does not take minutes.
    let area = u64::from(size.0) * u64::from(size.1);
    let speed = match area {
        0..=500_000 => 1,
        500_001..=2_000_000 => 5,
        _ => 10,
    };
    let mut out = Vec::new();
    let mut encoder = GifEncoder::new_with_speed(&mut out, speed);
    // A GIF counts the repeats after the first play; playing once is the
    // absence of a count.
    match doc.extras.timeline.loops {
        None => encoder.set_repeat(Repeat::Infinite)?,
        Some(0 | 1) => {}
        Some(n) => encoder.set_repeat(Repeat::Finite((n - 1).min(65_535) as u16))?,
    }
    let mut rounded = false;
    for (frame, delay_ms) in frames {
        let mut pixels = shown(doc, frame, size)?;
        for p in &mut pixels {
            *p = if p[3] < 128 {
                [0; 4]
            } else {
                [p[0], p[1], p[2], 255]
            };
        }
        // GIF counts in hundredths of a second.
        let hundredths = ((delay_ms + 5) / 10).max(1);
        rounded |= hundredths * 10 != delay_ms;
        let image = RgbaImage::from_raw(size.0, size.1, pixels.as_flattened().to_vec())
            .ok_or_else(|| IoError::Unsupported("a frame had the wrong size".into()))?;
        let delay = Delay::from_numer_denom_ms(hundredths * 10, 1);
        encoder.encode_frame(Frame::from_parts(image, 0, 0, delay))?;
    }
    drop(encoder);
    notes.push(
        "GIF keeps at most 256 colors in each frame and no partial \
         transparency: pixels more than half see-through became empty and the rest solid."
            .to_owned(),
    );
    if rounded {
        notes.push("GIF counts in hundredths of a second, so frame times were rounded.".to_owned());
    }
    if doc.extras.timeline.frames.iter().any(|f| f.delay_ms < 20) {
        notes.push(
            "Many browsers show a GIF frame shorter than 20 ms as 100 ms; use 20 ms or more."
                .to_owned(),
        );
    }
    Ok((out, notes))
}

/// `quality` is 0 to 100 for lossy, or `None` for lossless.
pub fn webp(
    doc: &Document,
    size: (u32, u32),
    quality: Option<f32>,
) -> Result<(Vec<u8>, Vec<String>), IoError> {
    if size.0 > WEBP_SIDE || size.1 > WEBP_SIDE {
        return Err(IoError::Unsupported(
            "WebP is limited to 16383 pixels per side".into(),
        ));
    }
    let (frames, notes) = plan(doc);
    let bytes = u64::from(size.0) * u64::from(size.1) * 4 * frames.len() as u64;
    if bytes > WEBP_BYTES {
        return Err(IoError::Unsupported(
            "the animation is too large to write as WebP in one go; \
             make the picture smaller or use fewer frames"
                .into(),
        ));
    }
    let mut config = WebPConfig::new()
        .map_err(|()| IoError::Unsupported("the WebP encoder could not be set up".into()))?;
    match quality {
        Some(q) => config.quality = q.clamp(0.0, 100.0),
        None => config.lossless = 1,
    }
    let mut pictures = Vec::with_capacity(frames.len());
    let mut at = 0u32;
    for (frame, delay_ms) in &frames {
        pictures.push((at, shown(doc, *frame, size)?));
        at = at.saturating_add(*delay_ms);
    }
    let mut encoder = AnimEncoder::new(size.0, size.1, &config);
    encoder.set_loop_count(match doc.extras.timeline.loops {
        None => 0,
        Some(n) => i32::try_from(n.clamp(1, 65_535)).unwrap_or(1),
    });
    for (at, pixels) in &pictures {
        let at = i32::try_from(*at).unwrap_or(i32::MAX);
        encoder.add_frame(AnimFrame::from_rgba(
            pixels.as_flattened(),
            size.0,
            size.1,
            at,
        ));
    }
    let memory = encoder
        .try_encode()
        .map_err(|e| IoError::Unsupported(format!("the WebP encoder failed: {e:?}")))?;
    let mut out = memory.to_vec();
    // The encoder cannot be told how long the last frame stays.
    if let Some((_, last)) = frames.last() {
        super::webp_time::set_last_frame(&mut out, *last);
    }
    Ok((out, notes))
}
