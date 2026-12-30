//! Where the task bar goes.

use egui::{Pos2, Rect, Vec2, pos2};

/// Keeps a bar whose corner is `at` in the picture area.
pub(super) fn inside(at: Pos2, bar: Vec2, area: Rect) -> Pos2 {
    let edge = 4.0;
    let clamp = |v: f32, low: f32, high: f32, size: f32| {
        v.clamp(low + edge, (high - size - edge).max(low + edge))
    };
    pos2(
        clamp(at.x, area.left(), area.right(), bar.x),
        clamp(at.y, area.top(), area.bottom(), bar.y),
    )
}

/// Centred under a selection, or above it when there is no room below, and
/// always inside the picture area.
pub fn place(selection: Rect, bar: Vec2, area: Rect) -> Pos2 {
    let gap = 10.0;
    let below = selection.bottom() + gap;
    let y = if below + bar.y <= area.bottom() - 4.0 {
        below
    } else {
        selection.top() - gap - bar.y
    };
    inside(pos2(selection.center().x - bar.x / 2.0, y), bar, area)
}

/// Under the picture when there is room, or else over its lower edge.
pub(super) fn under_picture(picture: Rect, bar: Vec2, area: Rect) -> Pos2 {
    let low = area.bottom() - bar.y - 16.0;
    let seen = picture.intersect(area);
    let middle = if seen.is_positive() { seen } else { area };
    let y = (middle.bottom() + 12.0).min(low);
    inside(pos2(middle.center().x - bar.x / 2.0, y), bar, area)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::vec2;

    #[test]
    fn the_bar_lies_under_the_picture_or_over_its_foot() {
        let area = Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 800.0));
        let bar = vec2(200.0, 40.0);
        let small = Rect::from_center_size(area.center(), vec2(300.0, 300.0));
        assert_eq!(under_picture(small, bar, area), pos2(400.0, 562.0));
        let large = Rect::from_center_size(area.center(), vec2(3000.0, 3000.0));
        assert_eq!(under_picture(large, bar, area), pos2(400.0, 744.0));
    }
}
