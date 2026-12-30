//! A little stroke drawn with the current brush, so changes can be seen.

use egui::{ColorImage, Context, Id, TextureHandle, TextureId, TextureOptions, Ui};
use photogon_core::color::{BLACK, WHITE};
use photogon_core::composite::flatten;
use photogon_core::paint::preset::BrushPreset;
use photogon_core::paint::{
    BrushImages, BrushSettings, ColourDynamics, Dynamics, Scatter, Stroke, StrokeKit, StrokeMode,
    Symmetry,
};
use photogon_core::{Document, Layer};

use crate::app::PhotogonApp;
use crate::brushes::Listed;

const W: u32 = 230;
const H: u32 = 58;

fn same_images(a: &BrushImages, b: &BrushImages) -> bool {
    let same = |x: &Option<std::sync::Arc<photogon_core::paint::Mask>>,
                y: &Option<std::sync::Arc<photogon_core::paint::Mask>>| match (x, y)
    {
        (Some(x), Some(y)) => std::sync::Arc::ptr_eq(x, y),
        (None, None) => true,
        _ => false,
    };
    same(&a.tip, &b.tip) && same(&a.texture, &b.texture) && same(&a.dual, &b.dual)
}

/// The brush drawn along a wave on white, as an image.
pub fn render(brush: &BrushSettings, images: &BrushImages) -> ColorImage {
    let mut doc = Document::new(W, H, Some(WHITE));
    let id = doc.active.unwrap_or_else(|| {
        let layer = Layer::raster(doc.allocate_id(), "Preview");
        doc.insert_top(layer)
    });
    // A preview shows the brush at a size that fits the strip.
    let mut b = *brush;
    b.size = b.size.min(H as f32 * 0.7);
    b.symmetry = Symmetry::Off;
    b.seed = 1;
    let points: Vec<(f32, f32)> = (0..=40)
        .map(|i| {
            let t = i as f32 / 40.0;
            (
                14.0 + t * (W as f32 - 28.0),
                H as f32 / 2.0 + (t * std::f32::consts::TAU).sin() * H as f32 * 0.22,
            )
        })
        .collect();
    let kit = StrokeKit {
        images: images.clone(),
        ..StrokeKit::default()
    };
    if let Some(mut stroke) =
        Stroke::begin_with(&mut doc, id, StrokeMode::Paint(BLACK), b, kit, points[0])
    {
        for p in &points[1..] {
            stroke.line_to(&mut doc, *p);
        }
        stroke.finish(&mut doc);
    }
    let pixels = flatten(&doc);
    ColorImage::from_rgba_unmultiplied([W as usize, H as usize], &pixels.concat())
}

pub fn show(ui: &mut Ui, brush: &BrushSettings, images: &BrushImages) {
    let key = Id::unique("brush-preview");
    let cached: Option<(BrushSettings, BrushImages, TextureHandle)> = ui.data(|d| d.get_temp(key));
    let texture = match cached {
        Some((b, i, t)) if b == *brush && same_images(&i, images) => t,
        _ => {
            let t = ui.ctx().load_texture(
                "brush-preview",
                render(brush, images),
                TextureOptions::LINEAR,
            );
            ui.data_mut(|d| d.insert_temp(key, (*brush, images.clone(), t.clone())));
            t
        }
    };
    ui.image((texture.id(), egui::vec2(W as f32, H as f32)));
}

/// Pixels along each side of a tip picture.
pub const TIP: u32 = 56;

/// The picture of a listed brush's tip, drawn once.
pub fn tip_of(app: &mut PhotogonApp, ctx: &Context, listed: &Listed) -> TextureId {
    let texture = app.brushes.tips.entry(listed.key());
    texture
        .or_insert_with(|| {
            let image = tip_picture(&listed.preset);
            ctx.load_texture("brush-tip", image, TextureOptions::LINEAR)
        })
        .id()
}

/// The tip of the brush in hand, drawn again when the brush changes.
pub fn tip_now(ctx: &Context, brush: &BrushSettings, images: &BrushImages) -> TextureId {
    // Size is left out: it does not change the picture much, and dragging it
    // would draw a new one every frame.
    let mut plain = *brush;
    (plain.size, plain.seed) = (30.0, 1);
    let key = Id::unique("brush-tip-now");
    let cached: Option<(BrushSettings, BrushImages, TextureHandle)> = ctx.data(|d| d.get_temp(key));
    if let Some((b, i, t)) = &cached
        && *b == plain
        && same_images(i, images)
    {
        return t.id();
    }
    let image = tip_picture(&BrushPreset {
        name: String::new(),
        folder: String::new(),
        settings: plain,
        images: images.clone(),
        mixing: None,
    });
    let t = ctx.load_texture("brush-tip-now", image, TextureOptions::LINEAR);
    let id = t.id();
    ctx.data_mut(|d| d.insert_temp(key, (plain, images.clone(), t)));
    id
}

/// One dab of the brush, black on clear.
pub fn tip_picture(preset: &BrushPreset) -> ColorImage {
    let mut doc = Document::new(TIP, TIP, None);
    let id = doc.active.unwrap_or_else(|| {
        let layer = Layer::raster(doc.allocate_id(), "Tip");
        doc.insert_top(layer)
    });
    let mut brush = preset.settings;
    // Small brushes look small, but every tip can still be made out.
    brush.size = (brush.size * 1.2).clamp(8.0, TIP as f32 * 0.86);
    brush.symmetry = Symmetry::Off;
    brush.scatter = Scatter::default();
    brush.dynamics = Dynamics::default();
    brush.colour = ColourDynamics::default();
    // Faint brushes would show as an empty square.
    (brush.flow, brush.opacity) = (1.0, 1.0);
    let kit = StrokeKit {
        images: preset.images.clone(),
        ..StrokeKit::default()
    };
    let middle = (TIP as f32 / 2.0, TIP as f32 / 2.0);
    let mode = StrokeMode::Paint(BLACK);
    if let Some(mut stroke) = Stroke::begin_with(&mut doc, id, mode, brush, kit, middle) {
        stroke.finish(&mut doc);
    }
    let pixels = flatten(&doc).concat();
    ColorImage::from_rgba_unmultiplied([TIP as usize, TIP as usize], &pixels)
}
