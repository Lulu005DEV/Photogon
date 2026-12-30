//! Drawing frames and artboards on the canvas: outlines, handles, names and
//! the + buttons.

use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, pos2, vec2};
use photogon_core::doc::FramePart;
use photogon_core::vector::bez_of;

use super::Tool;
use super::board_parts::{active_board, name_box, on_screen, plus_buttons};
use super::boarding::Boarding;
use super::box_drag::handles;
use super::frame_hits::{as_rect, has_handles};
use super::framing::Framing;
use super::overlay::{handle, line};
use crate::app::PhotogonApp;
use crate::canvas::view::View;
use crate::theme;

fn rubber(painter: &Painter, view: View, r: Rect, round: bool) {
    let r = on_screen(view, r);
    let stroke = Stroke::new(1.0, theme::mark());
    if round {
        painter.add(egui::Shape::ellipse_stroke(
            r.center(),
            r.size() / 2.0,
            stroke,
        ));
    }
    painter.rect_stroke(r, 0.0, stroke, StrokeKind::Middle);
}

fn box_handles(painter: &Painter, view: View, r: Rect) {
    for p in handles(r) {
        handle(painter, view.to_screen(p));
    }
}

/// The outline of a frame as points on screen, one list for each part.
fn outline(path: &photogon_core::doc::PenPath, to: impl Fn(Pos2) -> Pos2) -> Vec<Vec<Pos2>> {
    let mut parts: Vec<Vec<Pos2>> = Vec::new();
    let place = |p: kurbo::Point| to(pos2(p.x as f32, p.y as f32));
    kurbo::flatten(bez_of(&path.commands()), 0.3, |el| match el {
        kurbo::PathEl::MoveTo(p) => parts.push(vec![place(p)]),
        kurbo::PathEl::LineTo(p) => parts.last_mut().into_iter().for_each(|l| l.push(place(p))),
        kurbo::PathEl::ClosePath => {
            if let Some(l) = parts.last_mut()
                && let Some(&first) = l.first()
            {
                l.push(first);
            }
        }
        _ => {}
    });
    parts
}

pub fn frames(app: &PhotogonApp, painter: &Painter, view: View) {
    if let Framing::Draw { now, .. } = app.tools.framing {
        rubber(painter, view, now, app.tools.options.frame_round);
    }
    let Some(tab) = app.tab() else {
        return;
    };
    for layer in tab.doc.layers() {
        let Some(frame) = layer.frame().filter(|_| tab.doc.is_shown(layer.id)) else {
            continue;
        };
        let empty = tab.doc.is_empty_frame(layer.id);
        let active = tab.doc.active == Some(layer.id);
        if !empty && !active {
            continue;
        }
        let (dx, dy) = layer.props.offset;
        let shift = vec2(dx as f32, dy as f32);
        let color = if active {
            theme::mark()
        } else {
            Color32::from_gray(150)
        };
        for part in outline(&frame.outline, |p| view.to_screen(p + shift)) {
            painter.line(
                part.clone(),
                Stroke::new(3.0, Color32::from_black_alpha(90)),
            );
            painter.line(part, Stroke::new(1.0, color));
        }
        let r = as_rect(layer.own_box());
        let s = on_screen(view, r);
        if empty {
            let dark = Stroke::new(3.0, Color32::from_black_alpha(70));
            for stroke in [dark, Stroke::new(1.0, color)] {
                painter.line_segment([s.left_top(), s.right_bottom()], stroke);
                painter.line_segment([s.right_top(), s.left_bottom()], stroke);
            }
        }
        if active && has_handles(app) {
            box_handles(painter, view, r);
        }
        if active && tab.frame_part(layer.id) == FramePart::Content && !app.tools.pressed {
            content_box(app, painter, view, layer.id);
        }
    }
}

/// How far the picture of a frame goes on behind it.
fn content_box(app: &PhotogonApp, painter: &Painter, view: View, id: photogon_core::LayerId) {
    let area = app
        .tab()
        .and_then(|t| t.doc.part_box(id, FramePart::Content));
    let Some(r) = area.map(|r| on_screen(view, as_rect(r))) else {
        return;
    };
    let c = [
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
    ];
    for i in 0..4 {
        line(painter, c[i], c[(i + 1) % 4]);
    }
}

pub fn artboards(app: &PhotogonApp, painter: &Painter, view: View) {
    if let Boarding::Draw { now, .. } = app.tools.boarding {
        rubber(painter, view, now, false);
    }
    let Some(tab) = app.tab() else {
        return;
    };
    let tool = app.tools.current == Tool::Artboard;
    let mine = active_board(tab);
    for id in tab.doc.artboards() {
        let Some(layer) = tab.doc.layer(id).filter(|_| tab.doc.is_shown(id)) else {
            continue;
        };
        let Some(board) = layer.props.artboard else {
            continue;
        };
        let on = mine == Some(id);
        let color = if on { theme::mark() } else { theme::text_dim() };
        let place = name_box(view, board.rect(), &layer.props.name);
        painter
            .with_clip_rect(place.intersect(painter.clip_rect()))
            .text(
                place.left_center(),
                Align2::LEFT_CENTER,
                &layer.props.name,
                FontId::proportional(12.0),
                color,
            );
        if !tool {
            continue;
        }
        let r = as_rect(board.rect());
        let edge = Stroke::new(1.0, color);
        painter.rect_stroke(on_screen(view, r), 0.0, edge, StrokeKind::Outside);
        if on {
            box_handles(painter, view, r);
        }
    }
    let over = app.tools.hover.map(|(x, y)| view.to_screen(pos2(x, y)));
    for (_, at) in plus_buttons(app, view) {
        let hot = over.is_some_and(|o| o.distance(at) <= 12.0);
        let fill = if hot { theme::mark() } else { theme::raised() };
        painter.circle(at, 9.0, fill, Stroke::new(1.0, theme::mark()));
        let ink = Stroke::new(1.5, if hot { Color32::BLACK } else { theme::text() });
        painter.line_segment([at - vec2(4.0, 0.0), at + vec2(4.0, 0.0)], ink);
        painter.line_segment([at - vec2(0.0, 4.0), at + vec2(0.0, 4.0)], ink);
    }
}
