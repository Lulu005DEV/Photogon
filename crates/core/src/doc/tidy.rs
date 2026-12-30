//! Tidying a layer list: names that say what is on a layer, and layers with
//! nothing on them.

#[path = "tidying.rs"]
mod all;

use super::tidy_names::{color_name, made_up, main_color, shape_name, words};
use super::{Document, Layer, LayerId, LayerKind};

/// A layer and the name it could have.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rename {
    pub id: LayerId,
    pub from: String,
    pub to: String,
    /// The name it has was made up by the program, not by a person.
    pub automatic: bool,
}

impl Document {
    /// What a layer could be called, from what is on it. `None` where its
    /// kind says it all, as with adjustments.
    fn telling_name(&self, layer: &Layer) -> Option<String> {
        match &layer.props.kind {
            LayerKind::Text(t) => words(&t.text),
            LayerKind::Shape(s) => Some(shape_name(s)),
            LayerKind::Smart(s) => {
                let source = self.source(s.source)?;
                let name = source.name.trim();
                (!name.is_empty() && !made_up(name)).then(|| name.to_owned())
            }
            LayerKind::Raster if layer.pixel_bounds().is_empty() => None,
            LayerKind::Raster => Some(match main_color(self, layer) {
                Some(c) => format!("{} pixels", color_name(c)),
                None => "Picture".to_owned(),
            }),
            LayerKind::Group { children, .. } => {
                let top = children
                    .iter()
                    .rev()
                    .filter_map(|&c| self.layer(c))
                    .next()?;
                let name = if made_up(&top.props.name) {
                    self.telling_name(top)?
                } else {
                    top.props.name.clone()
                };
                let more = children.len() - 1;
                Some(if more == 0 {
                    format!("{name} group")
                } else {
                    format!("{name} and {more} more")
                })
            }
            LayerKind::Adjustment(_) | LayerKind::Fill(_) => None,
        }
    }

    /// The layers that could have a better name, top first. Those that
    /// people named are among them, marked as such.
    pub fn better_names(&self) -> Vec<Rename> {
        let mut out: Vec<Rename> = Vec::new();
        for row in self.all_rows() {
            let Some(layer) = self.layer(row.id).filter(|l| !l.is_background()) else {
                continue;
            };
            let Some(name) = self.telling_name(layer) else {
                continue;
            };
            let from = layer.props.name.clone();
            let mut to = name.clone();
            let mut n = 2;
            while out.iter().any(|r| r.to == to) {
                to = format!("{name} {n}");
                n += 1;
            }
            if to != from {
                let automatic = made_up(&from);
                out.push(Rename {
                    id: row.id,
                    from,
                    to,
                    automatic,
                });
            }
        }
        out
    }

    /// Layers with nothing on them: no pixels, no words, nothing inside.
    pub fn empty_layers(&self) -> Vec<LayerId> {
        let empty = |l: &Layer| match &l.props.kind {
            LayerKind::Raster => l.pixel_bounds().is_empty(),
            LayerKind::Text(t) => t.text.trim().is_empty(),
            LayerKind::Group { children, .. } => children.is_empty() && l.props.artboard.is_none(),
            _ => false,
        };
        let rows = self.all_rows();
        let layers = rows.iter().filter_map(|r| self.layer(r.id));
        layers
            .filter(|l| !l.is_background() && empty(l))
            .map(|l| l.id)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::TextSpec;

    #[test]
    fn layers_are_named_after_what_is_on_them() {
        let mut doc = Document::empty(50, 50);
        for (name, color) in [("Layer 1", [0u8, 0, 200]), ("My sky", [0, 0, 210])] {
            let mut layer = Layer::raster(doc.allocate_id(), name);
            for x in 0..20 {
                layer.pixels.set8(x, 5, [color[0], color[1], color[2], 255]);
            }
            doc.insert_top(layer);
        }
        let empty = Layer::raster(doc.allocate_id(), "Layer 2");
        let empty = doc.insert_top(empty);
        let text = TextSpec {
            text: "Sale ends\nthis weekend, so hurry up".into(),
            ..TextSpec::default()
        };
        let kind = LayerKind::Text(Box::new(text));
        let layer = Layer::new(doc.allocate_id(), "Text 1", kind);
        doc.insert_top(layer);
        let names: Vec<_> = doc
            .better_names()
            .into_iter()
            .map(|r| (r.from, r.to, r.automatic))
            .collect();
        let row = |a: &str, b: &str, c| (a.to_owned(), b.to_owned(), c);
        assert_eq!(
            names,
            [
                row("Text 1", "Sale ends this weekend, so…", true),
                row("My sky", "Blue pixels", false),
                row("Layer 1", "Blue pixels 2", true),
            ]
        );
        assert_eq!(doc.empty_layers(), [empty]);
    }
}
