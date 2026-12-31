//! Drawing what floats over the picture in Vanishing Point.

use super::draw::Eye;
use super::floats::handle;
use super::{Kit, Work};
use crate::tools::BOX_HANDLES as HANDLES;
use crate::tools::overlay;
use egui::epaint::Vertex;
use egui::{Color32, Mesh, Pos2, Shape, Stroke as Pen, Ui, pos2};
use photogon_core::vanish::Float;

/// The floating picture, drawn by the card as a net over each plane.
pub(super) fn float(eye: &Eye, w: &mut Work, ui: &Ui) {
    let Some((i, f)) = w.marquee.float.clone() else {
        w.shown_float = None;
        return;
    };
    let Some(sheet) = &w.sheets[i] else {
        return;
    };
    let same =
        |s: &(std::sync::Arc<_>, egui::TextureHandle)| std::sync::Arc::ptr_eq(&s.0, &f.picture);
    if !w.shown_float.as_ref().is_some_and(same) {
        let t = texture(ui, &f);
        w.shown_float = Some((f.picture.clone(), t));
    }
    let Some((_, texture)) = &w.shown_float else {
        return;
    };
    let color = Color32::WHITE.gamma_multiply(f.opacity);
    let n = 40;
    for p in &sheet.panels {
        let mut mesh = Mesh::with_texture(texture.id());
        let mut index = vec![None; (n + 1) * (n + 1)];
        // The part of the plane the float can reach, in even steps.
        let reach = f.size.0.hypot(f.size.1) / 2.0;
        let [l, t, r, b] = p.area;
        let (l, r) = (l.max(f.center.0 - reach), r.min(f.center.0 + reach));
        let (t, b) = (t.max(f.center.1 - reach), b.min(f.center.1 + reach));
        if l >= r || t >= b {
            continue;
        }
        for y in 0..=n {
            for x in 0..=n {
                let u = l + (r - l) * x as f64 / n as f64;
                let v = t + (b - t) * y as f64 / n as f64;
                let Some(at) = p.out(u, v) else {
                    continue;
                };
                let (s, q) = f.frame(u, v);
                let (s, q) = f.look(s, q);
                index[y * (n + 1) + x] = Some(mesh.vertices.len() as u32);
                mesh.vertices.push(Vertex {
                    pos: eye.on(at),
                    uv: inner(texture, s, q),
                    color,
                });
            }
        }
        for y in 0..n {
            for x in 0..n {
                let k = y * (n + 1) + x;
                let four = [index[k], index[k + 1], index[k + n + 1], index[k + n + 2]];
                if let [Some(a), Some(b), Some(c), Some(d)] = four {
                    mesh.add_triangle(a, b, c);
                    mesh.add_triangle(b, d, c);
                }
            }
        }
        eye.painter.add(Shape::mesh(mesh));
    }
    let round = [(-1, -1), (1, -1), (1, 1), (-1, 1), (-1, -1)];
    for pair in round.windows(2) {
        let (a, b) = (handle(&f, pair[0]), handle(&f, pair[1]));
        let pen = Pen::new(1.0, Color32::WHITE);
        for k in 0..12 {
            let at = |k: i32| {
                let t = f64::from(k) / 12.0;
                sheet.out(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
            };
            eye.line(at(k), at(k + 1), pen);
        }
    }
    if w.kit == Kit::Transform {
        for h in HANDLES {
            let (u, v) = handle(&f, h);
            if let Some(p) = sheet.out(u, v) {
                overlay::handle(eye.painter, eye.on(p));
            }
        }
    }
}

/// A place of the picture in its texture, which has a clear edge.
pub(super) fn inner(t: &egui::TextureHandle, s: f64, v: f64) -> Pos2 {
    let [w, h] = t.resolution().map(|v| v as f64);
    pos2(
        ((s * (w - 2.0) + 1.0) / w) as f32,
        ((v * (h - 2.0) + 1.0) / h) as f32,
    )
}

pub(super) fn texture(ui: &Ui, f: &Float) -> egui::TextureHandle {
    let p = &f.picture;
    let step = p.w.max(p.h).div_ceil(4000).max(1);
    let (w, h) = (p.w / step, p.h / step);
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    let mut pixels = vec![Color32::TRANSPARENT; (w + 2) * (h + 2)];
    for y in 0..h {
        for x in 0..w {
            let [r, g, b, a] = p.px[y * step * p.w + x * step].map(byte);
            pixels[(y + 1) * (w + 2) + x + 1] = Color32::from_rgba_unmultiplied(r, g, b, a);
        }
    }
    let image = egui::ColorImage::new([w + 2, h + 2], pixels);
    let options = egui::TextureOptions::LINEAR;
    ui.ctx().load_texture("plane-float", image, options)
}
