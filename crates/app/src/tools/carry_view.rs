//! The picture that is seen while Patch or Content-Aware Move is dragged.

use egui::{Color32, ColorImage, Context, Painter, TextureHandle, TextureOptions, pos2};
use photogon_core::composite::render_look;
use photogon_core::{Document, IRect, Plane};

use crate::canvas::view::View;

/// The longest side of the picture that is shown.
const SIDE: i32 = 700;

#[derive(Default)]
pub struct Moving {
    look: Option<TextureHandle>,
    /// How far away the pixels in it are from the area.
    from: Option<(i32, i32)>,
}

impl Moving {
    /// Takes the pixels `from` so far away, cut to the shape of `area`.
    pub fn look(&mut self, ctx: &Context, doc: &Document, area: &Plane<u8>, from: (i32, i32)) {
        if self.from == Some(from) {
            return;
        }
        let image = cut(doc, area, from);
        self.from = Some(from);
        match &mut self.look {
            Some(t) => t.set(image, TextureOptions::LINEAR),
            None => self.look = Some(ctx.load_texture("carry", image, TextureOptions::LINEAR)),
        }
    }

    /// Which pixels are shown, while there are any.
    pub fn from(&self) -> Option<(i32, i32)> {
        self.from
    }

    pub fn draw(&self, painter: &Painter, view: View, bounds: IRect, by: (i32, i32)) {
        let Some(look) = &self.look else {
            return;
        };
        let r = bounds.translate(by.0, by.1);
        let corner = |x: i32, y: i32| view.to_screen(pos2(x as f32, y as f32));
        // The view may be turned, so the four corners are placed one by one.
        let mut mesh = egui::Mesh::with_texture(look.id());
        for (at, uv) in [
            (corner(r.x, r.y), pos2(0.0, 0.0)),
            (corner(r.right(), r.y), pos2(1.0, 0.0)),
            (corner(r.right(), r.bottom()), pos2(1.0, 1.0)),
            (corner(r.x, r.bottom()), pos2(0.0, 1.0)),
        ] {
            mesh.vertices.push(egui::epaint::Vertex {
                pos: at,
                uv,
                color: Color32::WHITE,
            });
        }
        mesh.indices = vec![0, 1, 2, 0, 2, 3];
        painter.add(egui::Shape::mesh(mesh));
    }
}

/// Every pixel of a small area, or every so many of a large one.
fn cut(doc: &Document, area: &Plane<u8>, from: (i32, i32)) -> ColorImage {
    let b = area.content_bounds();
    let step = (b.w.max(b.h) / SIDE).max(1);
    let (pw, ph) = ((b.w / step).max(1), (b.h / step).max(1));
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    let mut px = Vec::with_capacity((pw * ph) as usize);
    let mut add = |colors: &[[f32; 4]], cover: &[u8]| {
        for x in 0..pw {
            let i = (x * step) as usize;
            let [r, g, bl, a] = colors[i].map(byte);
            let a = (u16::from(a) * u16::from(cover[i]) / 255) as u8;
            px.push(Color32::from_rgba_unmultiplied(r, g, bl, a));
        }
    };
    if step == 1 {
        let all = render_look(doc, b.translate(from.0, from.1));
        let cover = area.read_rect(b);
        let w = b.w as usize;
        for (colors, cover) in all.chunks(w).zip(cover.chunks(w)) {
            add(colors, cover);
        }
    } else {
        for y in 0..ph {
            let row = IRect::new(b.x, b.y + y * step, b.w, 1);
            let colors = render_look(doc, row.translate(from.0, from.1));
            add(&colors, &area.read_rect(row));
        }
    }
    ColorImage::new([pw as usize, ph as usize], px)
}
