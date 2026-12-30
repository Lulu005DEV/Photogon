//! Drawing the crop box: the darkened outside, guide lines, edges and handles.

use egui::{Color32, Painter, Pos2, Rect, Stroke, pos2};

use super::crop_box::CropBox;
use super::crop_guides;
use super::crop_options::CropOptions;
use super::overlay::{handle, line};
use crate::canvas::view::View;

const SHADE: Color32 = Color32::from_black_alpha(140);

/// `changing` is whether the box is being dragged just now.
pub fn draw(painter: &Painter, view: View, c: &CropBox, options: &CropOptions, changing: bool) {
    let corners = c.corners().map(|p| view.to_screen(p));
    if c.is_turned() {
        shade_quad(painter, &corners);
    } else {
        shade_upright(painter, Rect::from_min_max(corners[0], corners[2]));
    }
    crop_guides::draw(painter, corners, options, changing);
    for i in 0..4 {
        let (a, b) = (corners[i], corners[(i + 1) % 4]);
        painter.line_segment([a, b], Stroke::new(1.0, Color32::WHITE));
    }
    for at in c.handles() {
        handle(painter, view.to_screen(at));
    }
    if let Some((a, b)) = c.line {
        line(painter, view.to_screen(a), view.to_screen(b));
    }
}

/// Four bands around an upright box.
fn shade_upright(painter: &Painter, r: Rect) {
    let all = painter.clip_rect();
    for band in [
        Rect::from_min_max(all.min, pos2(all.right(), r.top())),
        Rect::from_min_max(pos2(all.left(), r.bottom()), all.max),
        Rect::from_min_max(pos2(all.left(), r.top()), pos2(r.left(), r.bottom())),
        Rect::from_min_max(pos2(r.right(), r.top()), pos2(all.right(), r.bottom())),
    ] {
        if band.is_positive() {
            painter.rect_filled(band, 0.0, SHADE);
        }
    }
}

/// Where a horizontal line at `y` crosses the convex quad, if it does.
fn span(corners: &[Pos2; 4], y: f32) -> Option<(f32, f32)> {
    let mut found: Option<(f32, f32)> = None;
    for i in 0..4 {
        let (a, b) = (corners[i], corners[(i + 1) % 4]);
        if (a.y <= y) == (b.y <= y) {
            continue;
        }
        let x = a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x);
        found = Some(found.map_or((x, x), |(lo, hi)| (lo.min(x), hi.max(x))));
    }
    found
}

/// A turned box is cut out of the shade one pixel row at a time.
pub(super) fn shade_quad(painter: &Painter, corners: &[Pos2; 4]) {
    let all = painter.clip_rect();
    let mut y = all.top();
    while y < all.bottom() {
        let row = (all.bottom() - y).min(1.0);
        let strip = |x0: f32, x1: f32| {
            if x1 > x0 {
                let r = Rect::from_min_max(pos2(x0, y), pos2(x1, y + row));
                painter.rect_filled(r, 0.0, SHADE);
            }
        };
        match span(corners, y + row / 2.0) {
            Some((lo, hi)) => {
                strip(all.left(), lo.clamp(all.left(), all.right()));
                strip(hi.clamp(all.left(), all.right()), all.right());
            }
            None => strip(all.left(), all.right()),
        }
        y += row;
    }
}
