//! How much paint a tip leaves on a pixel.

use super::BrushSettings;
use super::dab::Dab;
use super::mask_image::{BrushImages, Mask};
use super::parts::TipKind;

/// A dab, and how far it is turned.
pub(super) struct Laid<'a> {
    dab: &'a Dab,
    sin: f32,
    cos: f32,
}

impl BrushSettings {
    /// Where a dab's tip is on pixel centre `(px, py)`: 0 to 1.
    pub fn tip_at(&self, images: &BrushImages, dab: &Dab, px: f32, py: f32) -> f32 {
        self.tip_with(images, None, &self.lay(dab), (px, py))
    }

    /// The dab with its turning worked out, for many pixels.
    pub(super) fn lay<'a>(&self, dab: &'a Dab) -> Laid<'a> {
        let (sin, cos) = dab.angle.sin_cos();
        Laid { dab, sin, cos }
    }

    /// The same with the picture `own` that this dab has for itself.
    pub(super) fn tip_with(
        &self,
        images: &BrushImages,
        own: Option<&Mask>,
        &Laid { dab, sin, cos }: &Laid,
        (px, py): (f32, f32),
    ) -> f32 {
        let (dx, dy) = (px - dab.x, py - dab.y);
        let mut u = dx * cos + dy * sin;
        let mut v = (dy * cos - dx * sin) / dab.roundness;
        if dab.flip.0 {
            u = -u;
        }
        if dab.flip.1 {
            v = -v;
        }
        let tip = match own {
            Some(mask) => sampled(mask, dab.size, u, v),
            None => self.shape_at(images, dab, (u, v)),
        };
        if self.noise && tip > 0.0 && tip < 1.0 {
            return grainy(tip, self.seed, px, py);
        }
        tip
    }

    /// The tip's coverage at `(u, v)` from its middle, before any grain.
    fn shape_at(&self, images: &BrushImages, dab: &Dab, (u, v): (f32, f32)) -> f32 {
        match (self.tip, images.tip.as_deref()) {
            (TipKind::Sampled, Some(mask)) => sampled(mask, dab.size, u, v),
            (TipKind::Square, _) => {
                let edge = dab.size / 2.0 - u.abs().max(v.abs());
                if self.aliased {
                    f32::from(u8::from(edge >= 0.0))
                } else {
                    (edge + 0.5).clamp(0.0, 1.0)
                }
            }
            _ => self.coverage_sized(dab.size, u.hypot(v)),
        }
    }

    /// A dab's centre, snapped to the pixel grid for hard-edged brushes.
    pub fn snap(&self, size: f32, p: (f32, f32)) -> (f32, f32) {
        if !self.aliased {
            return p;
        }
        if (size.round() as i64) % 2 == 0 {
            (p.0.round(), p.1.round())
        } else {
            (p.0.floor() + 0.5, p.1.floor() + 0.5)
        }
    }
}

/// Grain for a half-covered spot. It depends only on the place, so dabs laid
/// over each other keep it instead of averaging it away.
fn grainy(tip: f32, seed: u32, px: f32, py: f32) -> f32 {
    let mut h = (px as i32 as u32).wrapping_mul(374_761_393)
        ^ (py as i32 as u32).wrapping_mul(668_265_263)
        ^ seed.wrapping_mul(2_147_483_647);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    let unit = ((h ^ (h >> 16)) & 0xFFFF) as f32 / 65_535.0;
    (tip + (unit - 0.5) * 2.0 * tip.min(1.0 - tip)).clamp(0.0, 1.0)
}

fn sampled(mask: &Mask, size: f32, u: f32, v: f32) -> f32 {
    let scale = size / mask.w.max(mask.h) as f32;
    mask.sample(
        u / scale + mask.w as f32 / 2.0,
        v / scale + mask.h as f32 / 2.0,
    )
}
