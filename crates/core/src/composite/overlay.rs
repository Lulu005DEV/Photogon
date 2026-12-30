//! Visible alpha and spot channels drawn over the picture on screen. They
//! are a view aid: exports and flattening never include them.

use super::sheets::print;
use crate::cms::{QuickMaskLook, ViewAids, working};
use crate::depth::Px;
use crate::doc::{ChannelKind, Document, SheetInk};
use crate::geom::IRect;

/// Alpha channels show their masked (black) areas in translucent red, as
/// Photoshop does. Spot channels are printed over the picture: a solid ink
/// hides what is below, a clear one lets it through.
pub fn draw_channels(doc: &Document, rect: IRect, pixels: &mut [Px]) {
    let spreads = working().spot;
    for channel in doc.channels().iter().filter(|c| c.visible) {
        let coverage = channel.plane.read_rect(rect);
        if let ChannelKind::Spot { color, solidity } = channel.kind {
            let ink = SheetInk { color, solidity };
            for (p, &c) in pixels.iter_mut().zip(&coverage).filter(|(_, c)| **c > 0) {
                on_paper(p, f32::from(c) / 255.0);
                print(p, 1.0 - f32::from(c) / 255.0, ink, spreads);
            }
            continue;
        }
        for (p, &c) in pixels.iter_mut().zip(&coverage) {
            let a = 0.5 * (1.0 - f32::from(c) / 255.0);
            if a <= 0.0 {
                continue;
            }
            let out_a = a + p[3] * (1.0 - a);
            for (i, red) in [1.0, 0.0, 0.0].into_iter().enumerate() {
                p[i] = (red * a + p[i] * p[3] * (1.0 - a)) / out_a;
            }
            p[3] = out_a;
        }
    }
}

/// Where the picture is clear, an ink lies on white paper.
fn on_paper(p: &mut Px, ink: f32) {
    let alpha = p[3] + (1.0 - p[3]) * ink;
    let white = (alpha - p[3]) / alpha.max(1e-6);
    for v in &mut p[..3] {
        *v += (1.0 - *v) * white;
    }
    p[3] = alpha;
}

/// Blends a translucent colour over the pixels where `covered` is low, or
/// high if the look says so.
fn tint(pixels: &mut [Px], covered: &[u8], look: QuickMaskLook) {
    let color = look.color.map(|v| f32::from(v) / 255.0);
    let strength = f32::from(look.opacity.min(100)) / 100.0;
    for (p, &c) in pixels.iter_mut().zip(covered) {
        let c = f32::from(c) / 255.0;
        let a = strength * if look.selected { c } else { 1.0 - c };
        if a <= 0.0 {
            continue;
        }
        let out_a = a + p[3] * (1.0 - a);
        for (i, v) in color.into_iter().enumerate() {
            p[i] = (v * a + p[i] * p[3] * (1.0 - a)) / out_a;
        }
        p[3] = out_a;
    }
}

/// Quick Mask and the red mask view: tints what the selection or a layer
/// mask leaves out.
pub fn draw_aids(doc: &Document, rect: IRect, pixels: &mut [Px], aids: &ViewAids) {
    if aids.quick_mask {
        // No selection means everything is selected.
        let covered = match &doc.selection {
            Some(plane) => plane.read_rect(rect),
            None => vec![255; rect.area()],
        };
        tint(pixels, &covered, aids.quick_look);
    }
    let values = |id| {
        doc.layer(id)
            .and_then(|layer| layer.mask_values(Some(doc.canvas()), rect))
    };
    if let Some(alone) = aids.mask_alone.and_then(values) {
        for (p, v) in pixels.iter_mut().zip(alone) {
            let v = f32::from(v) / 255.0;
            *p = [v, v, v, 1.0];
        }
        return;
    }
    if let Some(covered) = aids.mask_overlay.and_then(values) {
        tint(pixels, &covered, QuickMaskLook::default());
    }
}
