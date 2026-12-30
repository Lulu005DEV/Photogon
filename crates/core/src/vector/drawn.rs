//! Shapes as the pixels of a picture. In CMYK, Lab and 32-bit pictures the
//! colors of a gradient are mixed as the picture's own values.

use super::render_shape_in;
use super::shape::paint_boxes;
use crate::doc::{Document, LayerId, LayerKind, ShapeSpec, StrokeStyle};
use crate::fill::Fill;
use crate::geom::IRect;
use crate::mode::ColorMode;
use crate::space::{Cmyk, Lab, Linear, Rgb};
use crate::tile::{InkPx, Pixels, tiles_in};

fn varied(fill: Option<&Fill>) -> Option<&Fill> {
    fill.filter(|f| !matches!(f, Fill::Solid(_)))
}

/// A fill in the picture's own values, all numbers of them.
fn painted(doc: &Document, fill: &Fill, rect: IRect, bounds: IRect) -> Vec<InkPx> {
    let own = doc.own();
    let library = &doc.extras.patterns;
    if doc.info.mode == ColorMode::Cmyk {
        return fill.render_own::<Cmyk>(&own, library, rect, bounds);
    }
    let px = match doc.info.mode {
        ColorMode::Lab => fill.render_own::<Lab>(&own, library, rect, bounds),
        _ if doc.is_light() => fill.render_own::<Linear>(&own, library, rect, bounds),
        _ => fill.render_own::<Rgb>(&own, library, rect, bounds),
    };
    px.iter().map(|p| [p[0], p[1], p[2], p[3], 1.0]).collect()
}

/// A shape's picture, stored as `doc` stores its own.
pub fn drawn_shape(doc: &Document, spec: &ShapeSpec) -> Pixels {
    let inside = varied(spec.paint.as_ref());
    let line = varied(spec.stroke_paint.as_ref());
    if doc.is_rgb() || (inside.is_none() && line.is_none()) {
        return doc.adopt(Pixels::U8(render_shape_in(spec, &doc.extras.patterns)));
    }
    // Drawn with red inside and a blue line, every pixel tells how much of it
    // is which.
    let marks = ShapeSpec {
        fill: spec.fill.map(|_| [255, 0, 0, 255]),
        paint: None,
        stroke: spec.stroke.map(|s| StrokeStyle {
            color: [0, 0, 255, 255],
            ..s
        }),
        stroke_paint: None,
        ..spec.clone()
    };
    let marks = render_shape_in(&marks, &[]);
    let (within, around) = paint_boxes(spec);
    let own = doc.own();
    let plain = |c: Option<[u8; 4]>| own.whole(c.unwrap_or_default());
    let colors = (plain(spec.fill), plain(spec.stroke.map(|s| s.color)));
    let mut out = Pixels::new(doc.store());
    for coord in tiles_in(marks.tile_bounds()) {
        let rect = coord.rect();
        let shares = marks.read_rect(rect);
        if shares.iter().all(|p| p[3] == 0) {
            continue;
        }
        let paint = |fill: Option<&Fill>, bounds| fill.map(|f| painted(doc, f, rect, bounds));
        let (inner, outer) = (paint(inside, within), paint(line, around));
        let block: Vec<InkPx> = shares
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let sum = u16::from(m[0]) + u16::from(m[2]);
                let share = f32::from(m[2]) / f32::from(sum.max(1));
                let a = inner.as_ref().map_or(colors.0, |p| p[i]);
                let b = outer.as_ref().map_or(colors.1, |p| p[i]);
                let (wa, wb) = (a[3] * (1.0 - share), b[3] * share);
                let all = (wa + wb).max(1e-6);
                std::array::from_fn(|k| match k {
                    3 => (wa + wb) * f32::from(m[3]) / 255.0,
                    k => (a[k] * wa + b[k] * wb) / all,
                })
            })
            .collect();
        out.write_inks(rect, &block);
    }
    out
}

impl Document {
    /// A fill all over the canvas, stored as the picture stores its own, for
    /// a layer that lies at `at`.
    pub fn drawn_fill(&self, fill: &Fill, at: (i32, i32)) -> Pixels {
        let canvas = self.canvas();
        let mut out = Pixels::new(self.store());
        for coord in tiles_in(canvas) {
            let rect = coord.rect().intersect(canvas);
            let block = painted(self, fill, rect, canvas);
            out.write_inks(rect.translate(-at.0, -at.1), &block);
        }
        out
    }

    /// Draws a shape layer again from its description.
    pub fn redraw_shape(&mut self, id: LayerId) {
        let Some(LayerKind::Shape(spec)) = self.layer(id).map(|l| &l.props.kind) else {
            return;
        };
        let pixels = drawn_shape(self, spec);
        if let Some(layer) = self.layer_mut(id) {
            layer.pixels = pixels;
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::doc::{ShapeKind, StrokeAlign};
    use crate::fill::{ColorRamp, GradientFill};
    use crate::mode::ModeRequest;

    #[test]
    fn a_shape_with_a_gradient_mixes_inks() {
        let mut doc = Document::new(80, 60, Some([255; 4]));
        doc.convert_mode(&ModeRequest::Cmyk).unwrap();
        // Black ink alone and paper, as they would be picked.
        let words = |k: u16| [65_535, 65_535, 65_535, k];
        let typed = [([30, 30, 30], words(0)), ([255, 255, 255], words(65_535))];
        doc.learn(&typed.into_iter().collect());
        let ramp = ColorRamp::two([30, 30, 30, 255], [255, 255, 255, 255]);
        let spec = ShapeSpec {
            kind: ShapeKind::Rectangle { radius: 0.0 },
            width: 60.0,
            height: 40.0,
            fill: Some([0, 0, 0, 255]),
            paint: Some(Fill::Gradient(GradientFill {
                ramp,
                angle: 0.0,
                dither: false,
                ..GradientFill::default()
            })),
            stroke: Some(StrokeStyle {
                align: StrokeAlign::Inside,
                ..StrokeStyle::solid([30, 30, 30, 255], 4.0)
            }),
            ..ShapeSpec::default()
        };
        let pixels = drawn_shape(&doc, &spec);
        let row = pixels.read_inks(IRect::new(0, 20, 60, 1));
        assert!(
            row.iter().all(|p| p[0] > 0.999 && p[1] > 0.999),
            "no other ink"
        );
        assert!((row[30][4] - 0.5).abs() < 0.03, "{:?}", row[30]);
        assert!(row[1][4] < 0.01 && row[58][4] < 0.01, "the line is black");
    }
}
