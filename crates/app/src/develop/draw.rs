//! From the engine's pixels to textures.

use std::sync::Arc;

use egui::{Color32, ColorImage, Context, TextureFilter, TextureOptions};
use photogon_core::IRect;
use photogon_core::develop::{Block, Develop, Mask, Plan};

use super::session::Part;
use crate::canvas::on_screen::Colors;

/// What has to be on screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Want {
    pub(super) photo: usize,
    /// The settings after and before, where they are shown.
    pub(super) looks: [Option<Develop>; 2],
    pub(super) scale: f32,
    pub(super) rect: IRect,
    pub(super) clips: [bool; 2],
    pub(super) veil: Option<Mask>,
}

pub(super) struct Drawn {
    pub(super) block: Block,
    pub(super) image: ColorImage,
    pub(super) rect: IRect,
    pub(super) scale: f32,
}

/// `p` as it is shown, or a color that says it is clipped.
fn marked(p: [f32; 4], shown: [f32; 4], clips: [bool; 2]) -> [f32; 3] {
    let c = [p[0], p[1], p[2]];
    if clips[1] && c.iter().any(|v| *v >= 0.9985) {
        [0.95, 0.1, 0.1]
    } else if clips[0] && c.iter().any(|v| *v <= 0.0015) {
        [0.1, 0.35, 1.0]
    } else {
        [shown[0], shown[1], shown[2]]
    }
}

pub(super) fn draw(
    (plan, colors): (&Plan, &Colors),
    rect: IRect,
    scale: f32,
    want: &Want,
    first: bool,
) -> Drawn {
    let block = plan.render(rect, scale);
    let veil = want.veil.as_ref().filter(|_| first);
    let veil = veil.map(|m| plan.veil(m, rect, scale));
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    let mut shown = block.px.clone();
    colors.apply(&mut shown);
    let pixels = block
        .px
        .iter()
        .zip(shown)
        .enumerate()
        .map(|(i, (p, shown))| {
            let mut c = marked(*p, shown, want.clips);
            if let Some(v) = &veil {
                let much = f32::from(v[i]) / 255.0 * 0.55;
                let red = [0.93, 0.12, 0.15];
                (0..3).for_each(|k| c[k] += (red[k] - c[k]) * much);
            }
            let [r, g, b] = c.map(byte);
            Color32::from_rgba_unmultiplied(r, g, b, byte(p[3]))
        });
    let image = ColorImage::new([block.w, block.h], pixels.collect());
    Drawn {
        block,
        image,
        rect,
        scale,
    }
}

pub(super) fn keep(ctx: &Context, old: Option<Part>, new: Drawn, of: &Develop) -> Part {
    let options = TextureOptions {
        magnification: TextureFilter::Nearest,
        ..TextureOptions::LINEAR
    };
    // A quick picture is drawn larger than it is.
    let options = if new.scale < 1.0 {
        TextureOptions::LINEAR
    } else {
        options
    };
    let texture = match old {
        Some(mut p) => {
            p.texture.set(new.image, options);
            p.texture
        }
        None => ctx.load_texture("camera-raw", new.image, options),
    };
    Part {
        texture,
        block: Arc::new(new.block),
        rect: new.rect,
        scale: new.scale,
        of: of.clone(),
    }
}

/// A small picture for the filmstrip.
pub(super) fn thumbnail(ctx: &Context, b: &Block) -> egui::TextureHandle {
    let step = (b.w.max(b.h) / 180).max(1);
    let (w, h) = (b.w / step, b.h / step);
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    let pixels = (0..w * h).map(|i| {
        let p = b.px[(i / w) * step * b.w + (i % w) * step];
        Color32::from_rgb(byte(p[0]), byte(p[1]), byte(p[2]))
    });
    let image = ColorImage::new([w, h], pixels.collect());
    ctx.load_texture("camera-raw-small", image, TextureOptions::LINEAR)
}
