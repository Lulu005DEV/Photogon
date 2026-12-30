//! Colour emoji. Most emoji fonts store them as pictures (or layered
//! colour shapes) rather than plain outlines, so they are drawn as small
//! images placed where the glyph would go. Scale and rotation from the
//! layer transform do not reach them.

use cosmic_text::{FontSystem, SwashCache, SwashContent};

use super::layout::Layout;
use crate::color::Rgba8;
use crate::tile::Plane;

pub struct Picture {
    /// Index of the glyph this picture stands in for.
    pub glyph: usize,
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    /// Straight alpha RGBA.
    pub rgba: Vec<u8>,
}

/// Characters worth asking the font for a colour picture.
pub fn is_emoji(c: char) -> bool {
    matches!(c as u32,
        0x1F000..=0x1FAFF | 0x2190..=0x21FF | 0x2300..=0x23FF | 0x2600..=0x27BF
        | 0x2B00..=0x2BFF | 0x3030 | 0x303D | 0x3297 | 0x3299 | 0x200D | 0xFE0F | 0x20E3)
}

pub fn pictures(
    system: &mut FontSystem,
    cache: &mut SwashCache,
    layout: &Layout,
    chars: &[char],
) -> Vec<Picture> {
    let mut out = Vec::new();
    for (i, g) in layout.glyphs.iter().enumerate() {
        let covered = chars.get(g.chars.clone()).unwrap_or_default();
        if !covered.iter().any(|&c| is_emoji(c)) {
            continue;
        }
        let Some(image) = cache.get_image(system, g.key).clone() else {
            continue;
        };
        if image.content != SwashContent::Color {
            continue;
        }
        out.push(Picture {
            glyph: i,
            x: g.x.floor() as i32 + image.placement.left,
            y: g.y.round() as i32 - image.placement.top,
            w: image.placement.width,
            h: image.placement.height,
            rgba: image.data,
        });
    }
    out
}

fn over(dst: Rgba8, src: Rgba8) -> Rgba8 {
    let (sa, da) = (f32::from(src[3]) / 255.0, f32::from(dst[3]) / 255.0);
    let alpha = sa + da * (1.0 - sa);
    if alpha <= 0.0 {
        return [0; 4];
    }
    let mix = |i: usize| {
        ((f32::from(src[i]) * sa + f32::from(dst[i]) * da * (1.0 - sa)) / alpha).round() as u8
    };
    [mix(0), mix(1), mix(2), (alpha * 255.0).round() as u8]
}

/// Draws the pictures over `plane`, moved by `(dx, dy)`.
pub fn draw(plane: &mut Plane<Rgba8>, pictures: &[Picture], (dx, dy): (i32, i32)) {
    for p in pictures {
        for row in 0..p.h as i32 {
            for col in 0..p.w as i32 {
                let at = (row as usize * p.w as usize + col as usize) * 4;
                let Some(px) = p.rgba.get(at..at + 4) else {
                    continue;
                };
                if px[3] == 0 {
                    continue;
                }
                let (x, y) = (p.x + col + dx, p.y + row + dy);
                let src = [px[0], px[1], px[2], px[3]];
                plane.set(x, y, over(plane.get(x, y), src));
            }
        }
    }
}
