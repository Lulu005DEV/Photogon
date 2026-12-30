//! What layers refer to but do not hold themselves: the patterns they are
//! filled with and the originals of smart objects. Copied along with layers
//! that go to another document.

use std::collections::HashMap;

use super::{Document, Layer, LayerEffects, LayerKind, Source, StrokeFill};
use crate::fill::{Fill, Pattern, PatternRef};

#[derive(Clone, Debug, Default)]
pub(super) struct Refs {
    patterns: Vec<Pattern>,
    sources: Vec<Source>,
}

fn in_fill(fill: &mut Fill, f: &mut impl FnMut(&mut PatternRef)) {
    if let Fill::Pattern(p) = fill {
        f(&mut p.pattern);
    }
}

impl LayerEffects {
    /// Shows `f` every pattern the effects use.
    pub fn each_pattern(&mut self, f: &mut impl FnMut(&mut PatternRef)) {
        if let Some(p) = &mut self.pattern_overlay {
            f(&mut p.pattern.pattern);
        }
        for line in &mut self.stroke {
            if let StrokeFill::Pattern(p) = &mut line.fill {
                f(&mut p.pattern);
            }
        }
        if let Some(t) = self.bevel.as_mut().and_then(|b| b.texture.as_mut()) {
            f(&mut t.pattern.pattern);
        }
    }

    /// The numbers of the document's patterns the effects use.
    pub fn pattern_ids(&self) -> Vec<u32> {
        let mut ids = Vec::new();
        self.clone().each_pattern(&mut |p| {
            if let PatternRef::Doc(id) = p {
                ids.push(*id);
            }
        });
        ids
    }
}

/// Every pattern a layer uses, wherever it is.
fn patterns_of(layer: &mut Layer, f: &mut impl FnMut(&mut PatternRef)) {
    layer.props.effects.each_pattern(f);
    match &mut layer.props.kind {
        LayerKind::Fill(fill) => in_fill(fill, f),
        LayerKind::Shape(spec) => {
            if let Some(fill) = &mut spec.paint {
                in_fill(fill, f);
            }
        }
        _ => {}
    }
}

impl Refs {
    /// What `layers` of `doc` refer to.
    pub fn of(doc: &Document, layers: &[Layer]) -> Self {
        let mut wanted = Vec::new();
        let mut originals = Vec::new();
        for layer in layers {
            patterns_of(&mut layer.clone(), &mut |p| {
                if let PatternRef::Doc(id) = p {
                    wanted.push(*id);
                }
            });
            if let LayerKind::Smart(spec) = &layer.props.kind {
                originals.push(spec.source);
            }
        }
        let extras = &doc.extras;
        Self {
            patterns: (extras.patterns.iter())
                .filter(|p| wanted.contains(&p.id))
                .cloned()
                .collect(),
            sources: (extras.sources.iter())
                .filter(|s| originals.contains(&s.id))
                .cloned()
                .collect(),
        }
    }

    /// Makes sure `doc` has everything here, and points `layers` at it.
    /// The second document says what the pixels of the originals mean.
    pub fn bring(&self, (doc, of): (&mut Document, &Document), layers: &mut [Layer]) {
        let patterns: HashMap<u32, u32> = (self.patterns.iter())
            .filter_map(|p| Some((p.id, doc.use_pattern(p)?)))
            .collect();
        let sources: HashMap<u32, u32> = self
            .sources
            .iter()
            .map(|s| {
                // Pasted back into its own document, it shares the original.
                let same = doc.speaks_like(of);
                let here = same && doc.source(s.id).is_some_and(|own| own == s);
                let id = if here {
                    s.id
                } else {
                    let pixels = doc.carried(of, s.pixels.clone());
                    let id = doc.add_source(&s.name, s.w, s.h, pixels);
                    doc.keep_contents(id, s.contents.clone());
                    doc.set_link(id, s.link.clone());
                    id
                };
                (s.id, id)
            })
            .collect();
        for layer in layers {
            patterns_of(layer, &mut |p| {
                if let PatternRef::Doc(id) = p
                    && let Some(new) = patterns.get(id)
                {
                    *id = *new;
                }
            });
            if let LayerKind::Smart(spec) = &mut layer.props.kind
                && let Some(new) = sources.get(&spec.source)
            {
                spec.source = *new;
            }
        }
    }
}
