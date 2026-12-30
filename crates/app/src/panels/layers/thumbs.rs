//! Small previews of layers and masks, rebuilt only when their content changes.

use std::collections::HashMap;

use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use photogon_core::color::from_f32;
use photogon_core::doc::VectorMask;
use photogon_core::fill::{Fill, Pattern};
use photogon_core::space::Own;
use photogon_core::{IRect, Layer, LayerId, Pixels, Plane};

use super::thumb_picture::{Frame, render};
use crate::canvas::on_screen::Colors;
use crate::settings::panels::{PanelPrefs, ThumbSize};

enum Source {
    /// Its pixels, and which colors they were shown in.
    Pixels(Pixels, usize),
    /// A fill layer: its fill and how many patterns were defined.
    Fill(Box<Fill>, usize),
    Mask(Plane<u8>),
    Vector(Box<VectorMask>),
}

/// Which of a layer's pictures a thumbnail is.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Which {
    Layer,
    Mask,
    Vector,
    Filters,
}

struct Thumb {
    source: Source,
    offset: (i32, i32),
    canvas: (u32, u32),
    texture: TextureHandle,
}

#[derive(Default)]
pub struct Thumbnails {
    cache: HashMap<(LayerId, Which), Thumb>,
    size: ThumbSize,
    layer_bounds: bool,
    /// A stroke is being painted: the pictures wait until it is done.
    pub hold: bool,
}

impl Thumbnails {
    /// Takes the size and contents chosen in Panel Options.
    pub fn options(&mut self, prefs: &PanelPrefs) {
        if (self.size, self.layer_bounds) != (prefs.thumbs, prefs.thumbs_layer_bounds) {
            (self.size, self.layer_bounds) = (prefs.thumbs, prefs.thumbs_layer_bounds);
            self.cache.clear();
        }
    }

    fn frame(&self, layer: &Layer, canvas: (u32, u32)) -> Frame {
        let whole = IRect::new(0, 0, canvas.0 as i32, canvas.1 as i32);
        let bounds = self
            .layer_bounds
            .then(|| layer.pixel_bounds().intersect(whole));
        let area = bounds.filter(|b| !b.is_empty()).unwrap_or(whole);
        Frame {
            area,
            room: self.size.points(),
        }
    }

    /// The preview for a pixel layer, showing the whole canvas area.
    pub fn pixels(
        &mut self,
        ctx: &Context,
        layer: &Layer,
        canvas: (u32, u32),
        (own, colors): (&Own, &Colors),
    ) -> TextureHandle {
        let current = |s: &Source| matches!(s, Source::Pixels(p, m) if p.same_as(&layer.pixels) && *m == colors.mark());
        self.get(
            ctx,
            (layer.id, Which::Layer),
            layer,
            canvas,
            current,
            |frame| {
                let image = render(layer, frame, |x, y, checker| {
                    let mut p = own.look(&layer.pixels, IRect::new(x, y, 1, 1));
                    colors.apply(&mut p);
                    let p = from_f32(p[0]);
                    let a = u32::from(p[3]);
                    let over = |c: u8| ((u32::from(c) * a + checker * (255 - a)) / 255) as u8;
                    [over(p[0]), over(p[1]), over(p[2])]
                });
                (Source::Pixels(layer.pixels.clone(), colors.mark()), image)
            },
        )
    }

    /// The preview of a fill layer, a swatch of what it paints.
    pub fn fill(
        &mut self,
        ctx: &Context,
        layer: &Layer,
        canvas: (u32, u32),
        fill: &Fill,
        library: &[Pattern],
    ) -> TextureHandle {
        let current =
            |s: &Source| matches!(s, Source::Fill(f, n) if **f == *fill && *n == library.len());
        self.get(
            ctx,
            (layer.id, Which::Layer),
            layer,
            canvas,
            current,
            |frame| {
                let whole = IRect::new(0, 0, canvas.0 as i32, canvas.1 as i32);
                let image = render(layer, frame, |x, y, checker| {
                    let p = fill.render(library, IRect::new(x, y, 1, 1), whole)[0];
                    let over = |c: f32| (c * p[3] * 255.0 + checker as f32 * (1.0 - p[3])) as u8;
                    [over(p[0]), over(p[1]), over(p[2])]
                });
                (Source::Fill(Box::new(fill.clone()), library.len()), image)
            },
        )
    }

    /// The preview of a layer's mask.
    pub fn mask(
        &mut self,
        ctx: &Context,
        layer: &Layer,
        canvas: (u32, u32),
    ) -> Option<TextureHandle> {
        let mask = layer.mask.as_ref()?;
        Some(self.plane(ctx, layer, canvas, Which::Mask, mask))
    }

    /// The preview of the mask of a smart object's filters.
    pub fn filter_mask(
        &mut self,
        ctx: &Context,
        layer: &Layer,
        canvas: (u32, u32),
    ) -> Option<TextureHandle> {
        let mask = layer.filter_mask()?;
        Some(self.plane(ctx, layer, canvas, Which::Filters, mask))
    }

    fn plane(
        &mut self,
        ctx: &Context,
        layer: &Layer,
        canvas: (u32, u32),
        which: Which,
        mask: &Plane<u8>,
    ) -> TextureHandle {
        let current = |s: &Source| matches!(s, Source::Mask(m) if m.same_as(mask));
        self.get(ctx, (layer.id, which), layer, canvas, current, |frame| {
            let image = render(layer, frame, |x, y, _| [mask.get(x, y); 3]);
            (Source::Mask(mask.clone()), image)
        })
    }

    /// The preview of a layer's vector mask.
    pub fn vector(
        &mut self,
        ctx: &Context,
        layer: &Layer,
        canvas: (u32, u32),
    ) -> Option<TextureHandle> {
        let mask = layer.props.vector_mask.as_ref()?;
        let current = |s: &Source| matches!(s, Source::Vector(m) if (&m.path, m.hide) == (&mask.path, mask.hide));
        let key = (layer.id, Which::Vector);
        Some(self.get(ctx, key, layer, canvas, current, |frame| {
            // The path itself is made small, so a big picture costs no more.
            let area = frame.area;
            let (dx, dy) = layer.props.offset;
            let small = 128.0 / area.w.max(area.h).max(1) as f32;
            let place = move |x: f32, y: f32| {
                let x = (x + (dx - area.x) as f32) * small;
                [x, (y + (dy - area.y) as f32) * small]
            };
            let mut tiny = mask.clone();
            tiny.path.map(|p| place(p[0], p[1]));
            let cover = tiny.coverage(IRect::new(0, 0, 128, 128));
            let image = render(layer, frame, |x, y, _| {
                let [x, y] = place(x as f32, y as f32).map(|v| v.clamp(0.0, 127.0) as usize);
                [cover[y * 128 + x] / 2 + 90; 3]
            });
            (Source::Vector(mask.clone()), image)
        }))
    }

    fn get(
        &mut self,
        ctx: &Context,
        key: (LayerId, Which),
        layer: &Layer,
        canvas: (u32, u32),
        current: impl Fn(&Source) -> bool,
        make: impl FnOnce(&Frame) -> (Source, ColorImage),
    ) -> TextureHandle {
        if let Some(t) = self.cache.get(&key)
            && t.offset == layer.props.offset
            && t.canvas == canvas
            && (self.hold || current(&t.source))
        {
            return t.texture.clone();
        }
        let (source, image) = make(&self.frame(layer, canvas));
        let name = format!("thumb {} {}", key.0.0, key.1 as u8);
        let texture = ctx.load_texture(name, image, TextureOptions::LINEAR);
        let thumb = Thumb {
            source,
            offset: layer.props.offset,
            canvas,
            texture: texture.clone(),
        };
        self.cache.insert(key, thumb);
        texture
    }
}
