//! Painting a picture: the checkerboard behind it, its tiles and its edge.
//! Shared by the main canvas, Quick Compare and the extra panes and windows.

use egui::{Color32, Painter, Rect, Stroke, StrokeKind, pos2};
use photogon_core::{Document, IRect};

use super::cache::Cache;
use super::checker::Checker;
use super::turned;
use super::view::View;
use crate::theme;

/// Where the four corners of a `width` by `height` picture are on screen.
pub fn corners(view: View, width: u32, height: u32) -> [egui::Pos2; 4] {
    let (w, h) = (width as f32, height as f32);
    [pos2(0.0, 0.0), pos2(w, 0.0), pos2(w, h), pos2(0.0, h)].map(|p| view.to_screen(p))
}

/// The artboards on show. A picture that has some is transparent between
/// them, where the window shows through.
pub fn boards(doc: &Document) -> Vec<IRect> {
    let all = doc.artboards().into_iter();
    all.filter(|&id| doc.is_shown(id))
        .filter_map(|id| Some(doc.artboard(id)?.rect()))
        .collect()
}

/// The checkerboard, over the picture or over each artboard.
pub(crate) fn squares(
    painter: &Painter,
    view: View,
    checker: &Checker,
    size: (u32, u32),
    boards: &[IRect],
) {
    let whole = [IRect::new(0, 0, size.0 as i32, size.1 as i32)];
    let areas = if boards.is_empty() {
        &whole[..]
    } else {
        boards
    };
    // Checker squares stay the same size whatever the zoom.
    let side = 2.0 * checker.square;
    for r in areas {
        let (x, y) = (r.x as f32, r.y as f32);
        let (right, low) = (r.right() as f32, r.bottom() as f32);
        let c = [(x, y), (right, y), (right, low), (x, low)].map(|p| view.to_screen(p.into()));
        if view.is_plain() {
            let area = Rect::from_min_max(c[0], c[2]);
            let uv = Rect::from_min_size(pos2(0.0, 0.0), area.size() / side);
            painter.image(checker.texture.id(), area, uv, Color32::WHITE);
            continue;
        }
        let across = (c[1] - c[0]).length() / side;
        let down = (c[3] - c[0]).length() / side;
        let uv = [
            pos2(0.0, 0.0),
            pos2(across, 0.0),
            pos2(across, down),
            pos2(0.0, down),
        ];
        turned::textured(painter, checker.texture.id(), c, uv);
    }
}

/// How far the picture is repeated to every side at most.
const COPIES: i32 = 12;

/// The picture again and again round itself, as a pattern made of it will be.
fn copies(painter: &Painter, view: View, checker: &Checker, cache: &Cache, (w, h): (u32, u32)) {
    let seen = view.seen();
    let (w, h) = (w.max(1) as i32, h.max(1) as i32);
    let near = |v: i32| v.clamp(-COPIES, COPIES);
    let (left, right) = (seen.x.div_euclid(w), seen.right().div_euclid(w));
    let (top, low) = (seen.y.div_euclid(h), seen.bottom().div_euclid(h));
    for row in near(top)..=near(low) {
        for column in near(left)..=near(right) {
            if (row, column) == (0, 0) {
                continue;
            }
            let mut there = view;
            there.center -= egui::vec2((column * w) as f32, (row * h) as f32);
            squares(painter, there, checker, (w as u32, h as u32), &[]);
            let own = corners(there, w as u32, h as u32);
            let own = Rect::from_points(&own).intersect(painter.clip_rect());
            cache.draw(&painter.with_clip_rect(own), there);
        }
    }
}

/// Draws the picture. `painter` is clipped to the area it may use.
pub fn paint(
    painter: &Painter,
    view: View,
    checker: &Checker,
    cache: &Cache,
    (size, boards): ((u32, u32), &[IRect]),
) {
    let corners = corners(view, size.0, size.1);
    // A line round it would look like a part of the pattern.
    let wide = if view.tiled { 0.0 } else { 1.0 };
    let outline = Stroke::new(wide, theme::border());
    if view.tiled && boards.is_empty() {
        copies(painter, view, checker, cache, size);
    }
    squares(painter, view, checker, size, boards);
    if view.is_plain() {
        let canvas = Rect::from_min_max(corners[0], corners[2]);
        cache.draw(
            &painter.with_clip_rect(canvas.intersect(painter.clip_rect())),
            view,
        );
        if boards.is_empty() {
            painter.rect_stroke(canvas, 0.0, outline, StrokeKind::Outside);
        }
    } else {
        cache.draw(painter, view);
        if boards.is_empty() {
            turned::border(painter, corners, outline);
        }
    }
}
