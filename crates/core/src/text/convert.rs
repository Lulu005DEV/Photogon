//! What text can become: a selection, a shape or a path.

use kurbo::BezPath;

use super::FontLibrary;
use crate::doc::{
    Document, IDENTITY, Layer, LayerId, LayerKind, PathCmd, ShapeKind, ShapeSpec, TextSpec,
};
use crate::select::{self, SelectOp, fill_path};
use crate::transform;
use crate::vector::{commands_of, pen_of};

impl FontLibrary {
    /// Every outline of the text as one path, in layer coordinates.
    pub fn outline(&mut self, spec: &TextSpec) -> BezPath {
        let mut all = BezPath::new();
        for part in self.parts(spec) {
            all.extend(part.path.elements().iter().copied());
        }
        all
    }

    pub fn outline_commands(&mut self, spec: &TextSpec) -> Vec<PathCmd> {
        commands_of(&self.outline(spec))
    }
}

/// The text of layer `id`, if it is a text layer.
fn spec_of(doc: &Document, id: LayerId) -> Option<TextSpec> {
    match &doc.layer(id)?.props.kind {
        LayerKind::Text(spec) => Some(spec.as_ref().clone()),
        _ => None,
    }
}

/// Type mask: the shape of the text becomes the selection. Text on the
/// canvas is not changed; the caller removes the temporary text layer.
pub fn to_selection(
    doc: &mut Document,
    fonts: &mut FontLibrary,
    spec: &TextSpec,
    op: SelectOp,
    feather: f32,
) -> bool {
    let Some(path) = super::to_skia_path(&fonts.outline(spec)) else {
        return false;
    };
    let shape = fill_path(&path, doc.canvas(), true);
    select::apply(doc, shape, op, feather);
    true
}

/// Convert to Shape: the text layer becomes a shape layer with the same
/// outlines. Text in several colours becomes one shape layer per colour,
/// stacked above the first. Returns the new layers' ids (the first is the
/// converted layer itself).
pub fn to_shapes(doc: &mut Document, fonts: &mut FontLibrary, id: LayerId) -> Vec<LayerId> {
    let Some(spec) = spec_of(doc, id) else {
        return Vec::new();
    };
    let parts = fonts.parts(&spec);
    let mut made = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        let shape = ShapeSpec {
            kind: ShapeKind::Path {
                commands: commands_of(&part.path),
                holes: false,
            },
            width: 0.0,
            height: 0.0,
            fill: Some(part.color),
            stroke: None,
            transform: IDENTITY,
            paint: None,
            stroke_paint: None,
        };
        let kind = LayerKind::Shape(Box::new(shape));
        if i == 0 {
            if let Some(layer) = doc.layer_mut(id) {
                layer.props.kind = kind;
                layer.props.offset = (0, 0);
            }
            made.push(id);
        } else {
            let new = doc.allocate_id();
            let name = format!(
                "{} {}",
                doc.layer(id).map_or("Shape", |l| &l.props.name),
                i + 1
            );
            doc.active = made.last().copied();
            made.push(doc.insert_above_active(Layer::new(new, name, kind)));
        }
    }
    for &layer in &made {
        transform::refresh(doc, layer, fonts);
    }
    made
}

/// Create Work Path: the outlines are added to the document's paths.
pub fn to_work_path(doc: &mut Document, fonts: &mut FontLibrary, id: LayerId) -> bool {
    let Some(spec) = spec_of(doc, id) else {
        return false;
    };
    let commands = fonts.outline_commands(&spec);
    if commands.is_empty() {
        return false;
    }
    let name = doc
        .layer(id)
        .map_or_else(|| "Text".to_owned(), |l| l.props.name.clone());
    doc.paths.push(pen_of(&name, &commands));
    true
}
