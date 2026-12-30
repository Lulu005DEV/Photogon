//! What the Clone Stamp and Healing Brush draw on the canvas: a cross on each
//! source, and optionally the source itself under the brush.

use egui::{Align2, Color32, ColorImage, FontId, Painter, TextureOptions, Ui, pos2, vec2};
use photogon_core::IRect;

use super::Tool;
use super::overlay::line;
use super::retouch::{copy_from, plan};
use crate::app::PhotogonApp;
use crate::canvas::view::View;

/// The largest square the overlay copies, so a huge brush stays quick.
const MOST: i32 = 400;

pub fn draw(app: &PhotogonApp, ui: &Ui, painter: &Painter, view: View, hovered: bool) {
    if !matches!(app.tools.current, Tool::Stamp | Tool::Heal) {
        return;
    }
    crosses(app, painter, view);
    if app.tools.sources.overlay && hovered {
        overlay(app, ui, painter, view);
    }
}

/// A cross where the active source is, and a number on the others.
fn crosses(app: &PhotogonApp, painter: &Painter, view: View) {
    let sources = &app.tools.sources;
    for (i, slot) in sources.slots.iter().enumerate() {
        let Some(slot) = slot else {
            continue;
        };
        let mut at = slot.at;
        if i == sources.active {
            // While painting the cross follows the brush.
            if let (Some((x, y)), Some((dx, dy))) = (app.tools.hover, app.tools.clone_offset)
                && app.tools.pressed
            {
                at = (x + dx as f32, y + dy as f32);
            }
            let p = view.to_screen(pos2(at.0, at.1));
            line(painter, p - vec2(7.0, 0.0), p + vec2(7.0, 0.0));
            line(painter, p - vec2(0.0, 7.0), p + vec2(0.0, 7.0));
        }
        let p = view.to_screen(pos2(at.0, at.1)) + vec2(9.0, -9.0);
        let text = (i + 1).to_string();
        let font = FontId::proportional(11.0);
        painter.text(
            p + vec2(1.0, 1.0),
            Align2::LEFT_BOTTOM,
            &text,
            font.clone(),
            Color32::BLACK,
        );
        painter.text(p, Align2::LEFT_BOTTOM, text, font, Color32::WHITE);
    }
}

/// The copy as it would be painted, within the brush, at reduced opacity.
fn overlay(app: &PhotogonApp, ui: &Ui, painter: &Painter, view: View) {
    let (Some(tab), Some((hx, hy))) = (app.tab(), app.tools.hover) else {
        return;
    };
    let (Some(slot), Some(id)) = (app.tools.sources.current(), tab.doc.active) else {
        return;
    };
    let Some((offset, anchor)) = plan(&app.tools, (hx, hy)) else {
        return;
    };
    let radius =
        (app.tools.brush_at(1.0).unwrap_or_default().radius().ceil() as i32).clamp(1, MOST / 2);
    let (cx, cy) = (hx.floor() as i32, hy.floor() as i32);
    let side = radius * 2 + 1;
    let rect = IRect::new(cx - radius, cy - radius, side, side);
    let scope = app.tools.options.clone_scope;
    let Some(source) = copy_from(&tab.doc, id, scope, offset) else {
        return;
    };
    let pixels = source.warped(slot.warp(anchor)).look(rect);
    let opacity = app.tools.sources.overlay_opacity;
    let mut bytes = Vec::with_capacity(pixels.len() * 4);
    for (i, px) in pixels.iter().enumerate() {
        let (x, y) = (
            (i as i32 % side - radius) as f32,
            (i as i32 / side - radius) as f32,
        );
        let inside = x.hypot(y) <= radius as f32;
        let alpha = if inside { px[3] * opacity } else { 0.0 };
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        bytes.extend([byte(px[0]), byte(px[1]), byte(px[2]), byte(alpha)]);
    }
    let image = ColorImage::from_rgba_unmultiplied([side as usize, side as usize], &bytes);
    let texture = ui
        .ctx()
        .load_texture("clone-overlay", image, TextureOptions::LINEAR);
    let area = egui::Rect::from_min_max(
        view.to_screen(pos2(rect.x as f32, rect.y as f32)),
        view.to_screen(pos2(rect.right() as f32, rect.bottom() as f32)),
    );
    let whole = egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    painter.image(texture.id(), area, whole, Color32::WHITE);
}
