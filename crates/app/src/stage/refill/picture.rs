//! The picture with the sampling area over it, and the preview beside it.

use egui::{Color32, ColorImage, CursorIcon, Pos2, Rect, Shape, Stroke, TextureHandle};
use egui::{TextureOptions, Ui, pos2, vec2};
use photogon_core::{IRect, Plane, composite::render_look};

use super::{Kit, Work};
use crate::app::PhotogonApp;
use crate::tools::Tool as Any;
use crate::tools::input::{Phase, Pointer};

/// The longest side of the pictures made here.
const SIDE: usize = 1600;

fn put(ui: &Ui, slot: &mut Option<TextureHandle>, name: &str, image: ColorImage) {
    let options = TextureOptions::LINEAR;
    match slot {
        Some(t) => t.set(image, options),
        None => *slot = Some(ui.ctx().load_texture(name, image, options)),
    }
}

/// The green veil: every pixel of a mask that is `step` as coarse.
fn veil(w: &Work) -> ColorImage {
    let c = w.canvas;
    let step = (c.w.max(c.h) as usize).div_ceil(1024).max(1);
    let (pw, ph) = ((c.w as usize).div_ceil(step), (c.h as usize).div_ceil(step));
    let green = |v: u8| {
        let v = if w.excluded { 255 - v } else { v };
        let much = f32::from(v) / 255.0 * w.strength / 100.0;
        Color32::from_rgba_unmultiplied(40, 190, 70, (much * 255.0) as u8)
    };
    let mut px = Vec::with_capacity(pw * ph);
    for y in 0..ph {
        let row = IRect::new(0, (y * step) as i32, c.w, 1);
        let (sample, hole) = (w.sample.read_rect(row), w.hole.read_rect(row));
        for x in 0..pw {
            let i = (x * step).min(c.w as usize - 1);
            px.push(if hole[i] > 127 {
                Color32::TRANSPARENT
            } else {
                green(sample[i])
            });
        }
    }
    ColorImage::new([pw, ph], px)
}

/// The edge of the hole as short lines, coarse enough to be quick.
fn outline(hole: &Plane<u8>, canvas: IRect) -> Vec<[Pos2; 2]> {
    let area = hole.content_bounds().inflate(1).intersect(canvas);
    let step = (area.w.max(area.h) / 400).max(1);
    let (cols, rows) = (area.w / step + 1, area.h / step + 1);
    let on = |x: i32, y: i32| hole.get(area.x + x * step, area.y + y * step) > 127;
    let at = |x: i32, y: i32| pos2((area.x + x * step) as f32, (area.y + y * step) as f32);
    let mut out = Vec::new();
    for y in 0..rows {
        for x in 0..cols {
            if on(x, y) != on(x - 1, y) {
                out.push([at(x, y), at(x, y + 1)]);
            }
            if on(x, y) != on(x, y - 1) {
                out.push([at(x, y), at(x + 1, y)]);
            }
        }
    }
    out
}

pub(super) fn source(app: &mut PhotogonApp, ui: &mut Ui, w: &mut Work) {
    if w.redraw {
        let image = veil(w);
        put(ui, &mut w.veil, "refill-veil", image);
        w.edge = outline(&w.hole, w.canvas);
        w.redraw = false;
    }
    let size = (w.canvas.w as f32, w.canvas.h as f32);
    let tool = match w.kit {
        Kit::Hand => Any::Hand,
        Kit::Zoom => Any::Zoom,
        _ => Any::Brush,
    };
    let prefs = &app.settings.view;
    let shown = w.easel.show(ui, prefs, size, tool, "Sampling area");
    if let Some(tab) = app.tab() {
        let look = ((w.canvas.w as u32, w.canvas.h as u32), &[][..]);
        crate::canvas::picture::paint(&shown.painter, shown.view, &app.checker, &tab.cache, look);
    }
    let whole = shown.on_screen(Rect::from_min_size(Pos2::ZERO, vec2(size.0, size.1)));
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    if let (true, Some(t)) = (w.overlay && w.by_model != Some(true), &w.veil) {
        shown.painter.image(t.id(), whole, uv, Color32::WHITE);
    }
    for line in &w.edge {
        let line = line.map(|p| shown.view.to_screen(p));
        shown
            .painter
            .line_segment(line, Stroke::new(1.5, Color32::WHITE));
    }
    for p in &shown.pointers {
        match w.kit {
            Kit::Sample => paint(w, p),
            Kit::Lasso => lasso(w, p),
            _ => {}
        }
    }
    let line: Vec<Pos2> = w.lasso.iter().map(|p| shown.view.to_screen(*p)).collect();
    shown
        .painter
        .add(Shape::line(line, Stroke::new(1.5, Color32::WHITE)));
    if let Some(at) = shown.over {
        ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
        if w.kit == Kit::Sample {
            let r = (w.size / 2.0 * shown.view.scale()).max(2.0);
            let dark = Stroke::new(2.5, Color32::from_black_alpha(150));
            shown.painter.circle_stroke(at, r, dark);
            shown
                .painter
                .circle_stroke(at, r, Stroke::new(1.0, Color32::WHITE));
        }
    }
}

fn paint(w: &mut Work, p: &Pointer) {
    let at = pos2(p.x, p.y);
    if p.phase == Phase::Press {
        w.note_step();
        w.last = Some(at);
    }
    let Some(from) = w.last else {
        return;
    };
    if p.phase == Phase::Release {
        w.last = None;
        w.touch();
        return;
    }
    let value = if w.taking != p.alt { 0 } else { 255 };
    let r = w.size / 2.0;
    let area = IRect::from_corners(
        (from.x.min(at.x) - r) as i32 - 1,
        (from.y.min(at.y) - r) as i32 - 1,
        (from.x.max(at.x) + r) as i32 + 2,
        (from.y.max(at.y) + r) as i32 + 2,
    )
    .intersect(w.canvas);
    let way = at - from;
    let long = way.length_sq().max(1e-6);
    w.sample.update_rect(area, |x, y, old| {
        let q = pos2(x as f32 + 0.5, y as f32 + 0.5);
        let t = ((q - from).dot(way) / long).clamp(0.0, 1.0);
        if (from + way * t).distance(q) <= r {
            value
        } else {
            old
        }
    });
    w.last = Some(at);
    w.redraw = true;
}

/// Adds to what is filled, or takes from it.
fn lasso(w: &mut Work, p: &Pointer) {
    match p.phase {
        Phase::Press => w.lasso = vec![pos2(p.x, p.y)],
        Phase::Drag => w.lasso.push(pos2(p.x, p.y)),
        Phase::Release => {
            let points: Vec<(f32, f32)> = std::mem::take(&mut w.lasso)
                .iter()
                .map(|p| (p.x, p.y))
                .collect();
            if points.len() < 3 {
                return;
            }
            w.note_step();
            let shape = photogon_core::select::polygon(&points, w.canvas, true);
            let value = if w.taking != p.alt { 0.0 } else { 255.0 };
            let mut old = w.hole.read_rect(shape.rect);
            for (o, c) in old.iter_mut().zip(&shape.data) {
                let now = f32::from(*o);
                *o = (now + (value - now) * f32::from(*c) / 255.0).round() as u8;
            }
            w.hole.write_rect(shape.rect, &old);
            w.touch();
        }
    }
}

fn base(w: &Work) -> ColorImage {
    let c = w.canvas;
    let px = render_look(&w.doc, c);
    let step = (c.w.max(c.h) as usize).div_ceil(SIDE).max(1);
    let (pw, ph) = ((c.w as usize).div_ceil(step), (c.h as usize).div_ceil(step));
    let one = |i: usize| px[i / pw * step * c.w as usize + i % pw * step];
    let small = (0..pw * ph).map(one).collect();
    ColorImage::new([pw, ph], w.colors.pixels(small))
}

pub(super) fn preview(app: &mut PhotogonApp, ui: &mut Ui, w: &mut Work) {
    if w.base.is_none() {
        let image = base(w);
        put(ui, &mut w.base, "refill-base", image);
    }
    if let (None, Some(r)) = (&w.patch, &w.result) {
        let one = |([r, g, b, a], c): (&[f32; 4], &u8)| [*r, *g, *b, a * f32::from(*c) / 255.0];
        let px = r.px.iter().zip(&r.cover).map(one).collect();
        let size = [r.rect.w as usize, r.rect.h as usize];
        let image = ColorImage::new(size, w.colors.pixels(px));
        put(ui, &mut w.patch, "refill-patch", image);
    }
    let size = (w.canvas.w as f32, w.canvas.h as f32);
    let prefs = &app.settings.view;
    let shown = w.right.show(ui, prefs, size, Any::Hand, "Preview");
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    let whole = shown.on_screen(Rect::from_min_size(Pos2::ZERO, vec2(size.0, size.1)));
    if let Some(t) = &w.base {
        shown.painter.image(t.id(), whole, uv, Color32::WHITE);
    }
    if let (Some(t), Some(r)) = (&w.patch, &w.result) {
        let r = r.rect;
        let at = Rect::from_min_size(pos2(r.x as f32, r.y as f32), vec2(r.w as f32, r.h as f32));
        shown
            .painter
            .image(t.id(), shown.on_screen(at), uv, Color32::WHITE);
    }
    if w.running || w.stale {
        crate::stage::busy(&shown.painter);
    }
}
