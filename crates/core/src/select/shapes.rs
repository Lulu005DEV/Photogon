//! Coverage of marquee, ellipse and lasso shapes.

use tiny_skia::{FillRule, Path, PathBuilder, Rect};

use crate::geom::IRect;

/// How much each pixel of `rect` is covered, 0..=255.
pub struct Coverage {
    pub rect: IRect,
    pub data: Vec<u8>,
}

impl Coverage {
    pub fn empty() -> Self {
        Self {
            rect: IRect::new(0, 0, 0, 0),
            data: Vec::new(),
        }
    }

    pub fn at(&self, x: i32, y: i32) -> u8 {
        if self.rect.contains(x, y) {
            let i = (y - self.rect.y) as usize * self.rect.w as usize + (x - self.rect.x) as usize;
            self.data[i]
        } else {
            0
        }
    }
}

pub fn rectangle(rect: IRect, canvas: IRect) -> Coverage {
    let rect = rect.intersect(canvas);
    Coverage {
        rect,
        data: vec![255; rect.area()],
    }
}

pub fn ellipse(rect: IRect, canvas: IRect, anti_alias: bool) -> Coverage {
    let (x0, y0) = (rect.x as f32, rect.y as f32);
    let (x1, y1) = (rect.right() as f32, rect.bottom() as f32);
    let round = Rect::from_ltrb(x0, y0, x1, y1).and_then(|r| {
        let mut path = PathBuilder::new();
        crate::vector::oval(&mut path, r);
        path.finish()
    });
    match round {
        Some(path) => fill_path(&path, canvas, anti_alias),
        None => Coverage::empty(),
    }
}

pub fn polygon(points: &[(f32, f32)], canvas: IRect, anti_alias: bool) -> Coverage {
    let mut builder = PathBuilder::new();
    let mut points = points.iter();
    let Some(&(x, y)) = points.next() else {
        return Coverage::empty();
    };
    builder.move_to(x, y);
    for &(x, y) in points {
        builder.line_to(x, y);
    }
    builder.close();
    match builder.finish() {
        Some(path) => fill_path(&path, canvas, anti_alias),
        None => Coverage::empty(),
    }
}

/// Rasterises any closed path, clipped to the canvas.
pub fn fill_path(path: &Path, canvas: IRect, anti_alias: bool) -> Coverage {
    fill_path_with(path, canvas, anti_alias, FillRule::EvenOdd)
}

/// `fill_path` with a choice of fill rule.
pub fn fill_path_with(path: &Path, canvas: IRect, anti_alias: bool, rule: FillRule) -> Coverage {
    let b = path.bounds();
    let rect = IRect::from_corners(
        b.left().floor() as i32,
        b.top().floor() as i32,
        b.right().ceil() as i32,
        b.bottom().ceil() as i32,
    )
    .intersect(canvas);
    if rect.is_empty() {
        return Coverage::empty();
    }
    Coverage {
        rect,
        data: crate::vector::coverage_of(path, rect, rule, anti_alias),
    }
}
