//! Steps for a small copy of a picture, to show what an action does.

use super::edits::{Edit, grown};
use super::{Action, Fonts, Run, Step};
use crate::depth::Px;
use crate::doc::{Document, Layer, LayerKind};
use crate::geom::IRect;

fn scaled_kind(kind: &mut LayerKind, by: f64) {
    match kind {
        LayerKind::Text(t) => t.transform = grown(t.transform, by),
        LayerKind::Shape(s) => s.transform = grown(s.transform, by),
        _ => {}
    }
}

fn place((x, y): (i32, i32), by: f32) -> (i32, i32) {
    let at = |v: i32| (v as f32 * by).round() as i32;
    (at(x), at(y))
}

impl Edit {
    /// The same edit on a picture `by` times as large.
    fn scaled(&self, by: f32) -> Option<Self> {
        let mut edit = self.clone();
        match &mut edit {
            Self::Select(p) => *p = p.scaled(by)?,
            Self::NewLayer(props, mask) => {
                scaled_kind(&mut props.kind, f64::from(by));
                props.offset = place(props.offset, by);
                *mask = mask.as_ref().and_then(|m| m.scaled(by));
            }
            Self::Change(c) => {
                c.moved = c.moved.map(|m| place(m, by));
                if let Some(kind) = &mut c.kind {
                    scaled_kind(&mut kind.0, f64::from(by));
                    kind.1 = place(kind.1, by);
                }
            }
            Self::Transform(m) => {
                let grow = kurbo::Affine::scale(f64::from(by));
                *m = (grow * kurbo::Affine::new(*m) * grow.inverse()).as_coeffs();
            }
            Self::Paint(p) => {
                p.brush.size = (p.brush.size * by).max(0.5);
                for [x, y, _] in &mut p.points {
                    (*x, *y) = (*x * by, *y * by);
                }
            }
            _ => {}
        }
        Some(edit)
    }
}

impl Step {
    /// The step on a picture `by` times as large (below 1), as well as it can
    /// be shown there. `None` leaves it out.
    fn scaled(&self, by: f32) -> Option<Self> {
        let side = |v: u32| ((v as f32 * by).round() as u32).max(1);
        Some(match self {
            Self::Filter(f) => Self::Filter(f.reduced((1.0 / by).round().max(1.0) as i32)?),
            Self::Large(work) => Self::Large(Box::new(work.scaled(by))),
            &Self::ImageSize {
                width,
                height,
                method,
                styles,
            } => Self::ImageSize {
                width: side(width),
                height: side(height),
                method,
                styles,
            },
            &Self::Fit {
                width,
                height,
                enlarge,
            } => Self::Fit {
                width: side(width),
                height: side(height),
                enlarge,
            },
            Self::Edit(e) => Self::Edit(Box::new(e.scaled(by)?)),
            // What a script does cannot be made smaller.
            Self::Script(_) => return None,
            other => other.clone(),
        })
    }
}

impl Action {
    /// What the action makes of a small picture, `by` times as large as the
    /// one it stands for. Steps that cannot be shown are passed over.
    pub fn sample(&self, base: &[Px], size: (i32, i32), by: f32, fonts: &Fonts) -> Document {
        let mut doc = Document::empty(size.0 as u32, size.1 as u32);
        let mut layer = Layer::raster(doc.allocate_id(), "Background");
        layer.write_canvas(IRect::new(0, 0, size.0, size.1), base);
        let id = doc.insert_top(layer);
        doc.active = Some(id);
        let vars = std::collections::BTreeMap::new();
        let with = Run {
            fonts,
            vars: &vars,
            cancel: None,
        };
        for step in self.steps.iter().filter_map(|s| s.scaled(by)) {
            let _ = step.run(&mut doc, &with);
        }
        doc
    }
}
