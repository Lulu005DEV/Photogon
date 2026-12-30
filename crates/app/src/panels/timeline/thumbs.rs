//! Small pictures of frames. A picture is drawn again after any change to the
//! document, a few at a time, and the old one stays on screen until then.

use std::collections::HashMap;

use crate::canvas::on_screen::Colors;
use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use photogon_core::Document;
use photogon_core::composite::flatten;

/// Pictures of more pixels than this get no frame pictures at all.
const MAX_AREA: u64 = 64_000_000;
/// Pictures this big get one new frame picture a frame; others get three.
const BIG: u64 = 1_000_000;

struct Entry {
    state: u64,
    texture: TextureHandle,
}

#[derive(Default)]
pub struct Thumbs {
    /// The document the pictures belong to.
    owner: u64,
    small: HashMap<usize, Entry>,
    large: HashMap<usize, Entry>,
    left: usize,
}

impl Thumbs {
    /// Called once each time the panel is drawn.
    pub fn begin(&mut self, owner: u64, doc: &Document) {
        if self.owner != owner {
            *self = Self::default();
            self.owner = owner;
        }
        let area = u64::from(doc.width) * u64::from(doc.height);
        self.left = if area > BIG { 1 } else { 3 };
    }

    /// True when some picture is waiting to be drawn again.
    pub fn busy(&self, state: u64) -> bool {
        self.small
            .values()
            .chain(self.large.values())
            .any(|e| e.state != state)
    }

    /// The picture of frame `i`, no larger than `max` points: the new one if
    /// there is time to draw it, else the old one, else nothing.
    pub fn get(
        &mut self,
        ctx: &Context,
        doc: &Document,
        state: u64,
        i: usize,
        max: (u32, u32),
    ) -> Option<TextureHandle> {
        let large = max.0 > 100;
        let map = if large {
            &mut self.large
        } else {
            &mut self.small
        };
        let fresh = map.get(&i).is_some_and(|e| e.state == state);
        if !fresh && self.left > 0 {
            let image = render(doc, i, max)?;
            self.left -= 1;
            let texture =
                ctx.load_texture(format!("frame {i} {large}"), image, TextureOptions::LINEAR);
            map.insert(i, Entry { state, texture });
        }
        map.get(&i).map(|e| e.texture.clone())
    }
}

/// Frame `i` shrunk to fit inside `max`, over a light checkerboard.
fn render(doc: &Document, i: usize, max: (u32, u32)) -> Option<ColorImage> {
    let (w, h) = (doc.width as usize, doc.height as usize);
    if u64::from(doc.width) * u64::from(doc.height) > MAX_AREA {
        return None;
    }
    let shown = doc.frame_document(i)?;
    let mut flat = flatten(&shown);
    Colors::plain(doc).bytes(&mut flat);
    let scale = (max.0 as f32 / w as f32)
        .min(max.1 as f32 / h as f32)
        .min(1.0);
    let (tw, th) = (
        ((w as f32 * scale).round() as usize).max(1),
        ((h as f32 * scale).round() as usize).max(1),
    );
    let mut rgba = Vec::with_capacity(tw * th * 4);
    for y in 0..th {
        let (y0, y1) = (y * h / th, ((y + 1) * h / th).max(y * h / th + 1).min(h));
        for x in 0..tw {
            let (x0, x1) = (x * w / tw, ((x + 1) * w / tw).max(x * w / tw + 1).min(w));
            let mut sum = [0u32; 4];
            for sy in y0..y1 {
                for p in &flat[sy * w + x0..sy * w + x1] {
                    let a = u32::from(p[3]);
                    sum[0] += u32::from(p[0]) * a;
                    sum[1] += u32::from(p[1]) * a;
                    sum[2] += u32::from(p[2]) * a;
                    sum[3] += a;
                }
            }
            let count = ((y1 - y0) * (x1 - x0)) as u32;
            let alpha = sum[3] / count.max(1);
            let checker = if (x / 6 + y / 6) % 2 == 0 { 190 } else { 140 };
            for c in &sum[..3] {
                let colour = c.checked_div(sum[3]).unwrap_or(0);
                rgba.push(((colour * alpha + checker * (255 - alpha)) / 255) as u8);
            }
            rgba.push(255);
        }
    }
    Some(ColorImage::from_rgba_unmultiplied([tw, th], &rgba))
}
