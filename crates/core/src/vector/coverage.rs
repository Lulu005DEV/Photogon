//! Letters as Photoshop smooths them: each pixel is looked at in 4 by 4
//! points, and the number of them inside a letter becomes its opacity. Sharp
//! and Crisp have a step less, measured on files by Photoshop 2026 (see
//! `crates/compare/RESEARCH.md`).

use tiny_skia::{FillRule, IntSize, Mask, Path, Pixmap, Rect, Transform};

use super::paint_of;
use super::scan::{Grid, cover};
use crate::color::Rgba8;
use crate::doc::AntiAlias;
use crate::geom::IRect;

/// Opacity where this share of a pixel's 16 points is inside.
fn opacity(mode: AntiAlias, share: f32) -> u8 {
    match mode {
        AntiAlias::None | AntiAlias::Smooth | AntiAlias::Strong => (share * 255.0).round() as u8,
        AntiAlias::Sharp | AntiAlias::Crisp => ((share * 15.0 - 0.5).ceil() * 17.0) as u8,
    }
}

/// Fills `path`, whose place `rect` is on the picture, with one color.
pub fn fill(map: &mut Pixmap, rect: IRect, path: &Path, color: Rgba8, mode: AntiAlias) {
    let points = if mode == AntiAlias::None { 1 } else { 4 };
    let grid = Grid {
        rows: points,
        points: Some(points),
    };
    let shares = cover(path, rect, FillRule::Winding, grid);
    lay(
        map,
        shares.iter().map(|&c| opacity(mode, c)).collect(),
        color,
    );
}

/// Lays a color over a picture, as solid as `data` says at each pixel.
pub(super) fn lay(map: &mut Pixmap, data: Vec<u8>, color: Rgba8) {
    let mask = IntSize::from_wh(map.width(), map.height()).and_then(|s| Mask::from_vec(data, s));
    let all = Rect::from_xywh(0.0, 0.0, map.width() as f32, map.height() as f32);
    if let (Some(all), Some(mask)) = (all, mask) {
        map.fill_rect(all, &paint_of(color), Transform::identity(), Some(&mask));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sharp_and_crisp_have_sixteen_steps_and_the_others_seventeen() {
        let steps = |mode| {
            let all = (0..=16).map(|n| opacity(mode, n as f32 / 16.0));
            all.collect::<Vec<u8>>()
        };
        assert_eq!(steps(AntiAlias::Smooth)[7..10], [112, 128, 143]);
        assert_eq!(steps(AntiAlias::Crisp)[7..10], [119, 119, 136]);
        for mode in [AntiAlias::Sharp, AntiAlias::Crisp, AntiAlias::Smooth] {
            let steps = steps(mode);
            assert_eq!((steps[0], steps[16]), (0, 255));
        }
    }
}
