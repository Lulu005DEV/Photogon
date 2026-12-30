//! Dynamic Text: putting the text of a layer on a circle, an arch or a bow,
//! and straightening it again.

use kurbo::{Affine, Point};
use photogon_core::LayerId;
use photogon_core::doc::{DynamicShape, TextSpec};
use photogon_core::text::TextLine;

use crate::app::PhotogonApp;
use crate::tools::{spec_of, update_text};

/// The line's length and middle, for text that is on one already.
fn on_line(spec: &TextSpec) -> Option<(f32, (f32, f32))> {
    spec.dynamic()?;
    let line = TextLine::of(spec)?;
    let points: Vec<Point> = (0..=64).map(|i| line.at(i as f32 / 64.0).0).collect();
    let box_ = points
        .iter()
        .fold(kurbo::Rect::from_points(points[0], points[0]), |r, p| {
            r.union_pt(*p)
        });
    let c = box_.center();
    Some((line.total(), (c.x as f32, c.y as f32)))
}

/// Bends the text of a layer, or straightens it with `None`.
pub fn bend(app: &mut PhotogonApp, id: LayerId, shape: Option<DynamicShape>) {
    let Some(spec) = spec_of(app, id) else {
        return;
    };
    let fonts = app.fonts.clone();
    let now = on_line(&spec);
    if let Some(shape) = shape {
        let (width, middle) = now.unwrap_or_else(|| {
            let mut straight = spec.clone();
            (straight.on_path, straight.vertical) = (None, false);
            straight.text = straight.text.replace('\n', " ");
            straight.drop_box();
            let old = fonts.library().layout(&spec).frame(&spec);
            let width = fonts.library().straight_width(&straight);
            let middle = ((old.x0 + old.x1) / 2.0, (old.y0 + old.y1) / 2.0);
            (width, middle)
        });
        update_text(app, id, |s| {
            s.text = s.text.replace('\n', " ");
            s.vertical = false;
            s.make_dynamic(shape, width, middle);
        });
        return;
    }
    let Some((_, middle)) = now else {
        return;
    };
    update_text(app, id, |s| {
        s.on_path = None;
        let area = fonts.library().layout(s).area(None);
        let (x, y) = (
            middle.0 - (area.x0 + area.x1) / 2.0,
            middle.1 - (area.y0 + area.y1) / 2.0,
        );
        let by = Affine::translate((f64::from(x), f64::from(y)));
        s.transform = (Affine::new(s.transform) * by).as_coeffs();
    });
}
