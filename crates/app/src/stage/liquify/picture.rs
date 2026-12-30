//! Drawing the bent picture. The card does the bending: the picture is one
//! texture, laid over a net whose knots say where they look.

use egui::epaint::Vertex;
use egui::{Color32, ColorImage, CursorIcon, Mesh as Net, Painter, Pos2, Rect, Shape, Stroke, Ui};
use egui::{pos2, vec2};
use photogon_core::filter::liquify::{Mesh, Preview, Tool};

use super::{Kit, Work, backdrop, strokes};
use crate::app::PhotogonApp;
use crate::canvas::on_screen::Colors;
use crate::canvas::view::View;
use crate::tools::Tool as Any;

/// The picture with a clear edge, so that nothing is drawn beyond it.
pub(super) fn texture(p: &Preview, colors: &Colors) -> ColorImage {
    let (w, h) = (p.image.width, p.image.height);
    let mut pixels = vec![Color32::TRANSPARENT; (w + 2) * (h + 2)];
    let straight = |[r, g, b, a]: &[f32; 4]| {
        let by = if *a > 0.0 { 1.0 / a } else { 0.0 };
        [r * by, g * by, b * by, *a]
    };
    let shown = colors.pixels(p.image.data.iter().map(straight).collect());
    for (y, row) in shown.chunks_exact(w).enumerate() {
        pixels[(y + 1) * (w + 2) + 1..][..w].copy_from_slice(row);
    }
    ColorImage::new([w + 2, h + 2], pixels)
}

/// The knots in view, and how many are passed over between two of them.
struct Seen {
    cols: Vec<usize>,
    rows: Vec<usize>,
    step: f32,
}

fn seen(mesh: &Mesh, view: View, clip: Rect) -> Seen {
    let (cols, rows, step) = mesh.grid();
    // No finer than two points on the screen.
    let skip = (2.0 / (step * view.scale())).ceil().max(1.0) as usize;
    let (a, b) = (view.to_doc(clip.min), view.to_doc(clip.max));
    let line = |low: f32, high: f32, n: usize| {
        let from = (((low / step).floor().max(0.0) as usize) / skip * skip).min(n - 1);
        let to = ((high / step).ceil().max(0.0) as usize + skip).min(n - 1);
        let mut list: Vec<usize> = (from..=to).step_by(skip).collect();
        if list.last() != Some(&to) {
            list.push(to);
        }
        list
    };
    Seen {
        cols: line(a.x, b.x, cols),
        rows: line(a.y, b.y, rows),
        step,
    }
}

fn net(
    s: &Seen,
    id: egui::TextureId,
    mut knot: impl FnMut(usize, usize) -> (Pos2, Color32),
) -> Net {
    let mut net = Net::with_texture(id);
    let wide = s.cols.len() as u32;
    for &j in &s.rows {
        for &i in &s.cols {
            let (uv, color) = knot(i, j);
            net.vertices.push(Vertex {
                pos: pos2(i as f32 * s.step, j as f32 * s.step),
                uv,
                color,
            });
        }
    }
    for y in 0..s.rows.len().saturating_sub(1) as u32 {
        for x in 0..wide.saturating_sub(1) {
            let k = y * wide + x;
            net.add_triangle(k, k + 1, k + wide);
            net.add_triangle(k + 1, k + wide + 1, k + wide);
        }
    }
    net
}

pub(super) fn show(app: &mut PhotogonApp, ui: &mut Ui, w: &mut Work) {
    let size = (w.doc.width as f32, w.doc.height as f32);
    let tool = match w.kit {
        Kit::Hand => Any::Hand,
        Kit::Zoom => Any::Zoom,
        Kit::Tool(_) => Any::Brush,
    };
    let prefs = &app.settings.view;
    let shown = w.easel.show(ui, prefs, size, tool, "Liquify picture");
    let view = shown.view;
    let whole = shown.on_screen(Rect::from_min_size(Pos2::ZERO, vec2(size.0, size.1)));
    let painter = shown
        .painter
        .with_clip_rect(whole.intersect(shown.painter.clip_rect()));
    let count = (size.0 as u32, size.1 as u32);
    crate::canvas::picture::squares(&painter, view, &app.checker, count, &[]);
    let parts = seen(&w.mesh, view, painter.clip_rect());
    let front = w.backdrop.in_front();
    if !front {
        backdrop::draw(ui, w, &painter, whole);
    }
    if w.look.picture {
        picture(w, &painter, view, &parts, size);
    }
    if front {
        backdrop::draw(ui, w, &painter, whole);
    }
    if w.look.mask {
        held(w, &painter, view, &parts);
    }
    if w.look.mesh {
        lines(w, &painter, view, size);
    }
    for p in &shown.pointers {
        strokes::pointer(w, ui, p);
    }
    strokes::standing(w, ui, &shown);
    if let (Kit::Tool(tool), Some(at)) = (w.kit, shown.over) {
        ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
        let r = (w.size / 2.0 * view.scale()).max(2.0);
        let color = if matches!(tool, Tool::Freeze | Tool::Thaw) {
            Color32::from_rgb(255, 170, 170)
        } else {
            Color32::WHITE
        };
        shown
            .painter
            .circle_stroke(at, r, Stroke::new(2.5, Color32::from_black_alpha(150)));
        shown.painter.circle_stroke(at, r, Stroke::new(1.0, color));
    }
}

/// Puts the knots of a net where they are on the screen.
fn placed(mut net: Net, view: View) -> Shape {
    for v in &mut net.vertices {
        v.pos = view.to_screen(v.pos);
    }
    Shape::mesh(net)
}

fn picture(w: &Work, painter: &Painter, view: View, parts: &Seen, size: (f32, f32)) {
    let Some(texture) = &w.source else {
        return;
    };
    let [tw, th] = texture.resolution();
    // The texture has one clear pixel round the picture.
    let place = |v: f32, of: f32, t: usize| (v / of * (t - 2) as f32 + 1.0) / t as f32;
    let color = Color32::WHITE.gamma_multiply(w.backdrop.over());
    let net = net(parts, texture.id(), |i, j| {
        let (look, _) = w.mesh.node(i, j);
        let (x, y) = (
            i as f32 * parts.step + look[0],
            j as f32 * parts.step + look[1],
        );
        (pos2(place(x, size.0, tw), place(y, size.1, th)), color)
    });
    painter.add(placed(net, view));
}

/// The frozen parts in red.
fn held(w: &Work, painter: &Painter, view: View, parts: &Seen) {
    if !w.mesh.is_held() {
        return;
    }
    let net = net(parts, egui::TextureId::default(), |i, j| {
        let (_, held) = w.mesh.node(i, j);
        let color = Color32::from_rgba_unmultiplied(230, 40, 45, (held * 130.0) as u8);
        (egui::epaint::WHITE_UV, color)
    });
    painter.add(placed(net, view));
}

/// The grid as the strokes have bent it.
fn lines(w: &Work, painter: &Painter, view: View, size: (f32, f32)) {
    let gap = size.0.max(size.1) / [72.0, 36.0, 18.0][w.look.cells.min(2)];
    let pen = Stroke::new(1.0, Color32::from_rgb(120, 190, 255).gamma_multiply(0.75));
    let at = |x: f32, y: f32| {
        let (x, y) = w.mesh.moved(x, y);
        view.to_screen(pos2(x, y))
    };
    let count = |v: f32| (v / gap).ceil() as usize;
    let along = |n: usize| (0..=2 * n).map(|i| i as f32 * gap / 2.0);
    for i in 0..=count(size.0) {
        let x = i as f32 * gap;
        let line = along(count(size.1)).map(|y| at(x, y)).collect();
        painter.add(Shape::line(line, pen));
    }
    for j in 0..=count(size.1) {
        let y = j as f32 * gap;
        let line = along(count(size.0)).map(|x| at(x, y)).collect();
        painter.add(Shape::line(line, pen));
    }
}
