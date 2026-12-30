//! What a step of an action changes about a layer.

use serde::{Deserialize, Serialize};

use crate::blend::BlendMode;
use crate::doc::{Document, LayerId, LayerKind, LayerProps};

/// What changed about a layer; what did not is left out.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Change {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visible: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blend: Option<BlendMode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clipped: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locks: Option<crate::doc::Locks>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effects: Option<Box<crate::doc::LayerEffects>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub advanced: Option<crate::doc::Advanced>,
    /// How far it was moved.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub moved: Option<(i32, i32)>,
    /// New text, shape, fill or adjustment, and where the layer lies.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<Box<(LayerKind, (i32, i32))>>,
}

/// The words for what kind of layer it is.
pub(super) fn kind_name(kind: &LayerKind) -> String {
    match kind {
        LayerKind::Text(_) => "text ".to_owned(),
        LayerKind::Shape(_) => "shape ".to_owned(),
        LayerKind::Adjustment(a) => format!("{} ", super::readable(&format!("{a:?}"))),
        LayerKind::Fill(_) => "fill ".to_owned(),
        _ => String::new(),
    }
}

impl Change {
    pub(super) fn label(&self) -> String {
        let mut what = Vec::new();
        if let Some(kind) = &self.kind {
            what.push(kind_name(&kind.0).trim_end().to_owned());
        }
        let named = [
            (self.name.is_some(), "name"),
            (self.visible.is_some(), "visibility"),
            (self.opacity.is_some(), "opacity"),
            (self.blend.is_some(), "blend mode"),
            (self.clipped.is_some(), "clipping"),
            (self.label.is_some(), "color label"),
            (self.locks.is_some(), "locks"),
            (self.effects.is_some(), "style"),
            (self.advanced.is_some(), "blending options"),
            (self.moved.is_some(), "position"),
        ];
        let named = named.into_iter().filter(|n| n.0);
        what.extend(named.map(|n| n.1.to_owned()));
        format!("Set layer {}", what.join(", "))
    }

    /// What it takes to get from one state of a layer to another. `None` if
    /// something changed that is not among it.
    pub(super) fn between(a: &LayerProps, b: &LayerProps) -> Option<Self> {
        fn new<T: PartialEq + Clone>(a: &T, b: &T) -> Option<T> {
            (a != b).then(|| b.clone())
        }
        let described = matches!(
            b.kind,
            LayerKind::Text(_)
                | LayerKind::Shape(_)
                | LayerKind::Adjustment(_)
                | LayerKind::Fill(_)
        );
        let kind = (a.kind != b.kind).then(|| Box::new((b.kind.clone(), b.offset)));
        if kind.is_some() && !described {
            return None;
        }
        let by = (b.offset.0 - a.offset.0, b.offset.1 - a.offset.1);
        let change = Self {
            name: new(&a.name, &b.name),
            visible: new(&a.visible, &b.visible),
            opacity: new(&a.opacity, &b.opacity),
            blend: new(&a.blend, &b.blend),
            clipped: new(&a.clipped, &b.clipped),
            label: new(&a.label, &b.label),
            locks: new(&a.locks, &b.locks),
            effects: new(&a.effects, &b.effects).map(Box::new),
            advanced: new(&a.advanced, &b.advanced),
            moved: (kind.is_none() && by != (0, 0)).then_some(by),
            kind,
        };
        let mut c = a.clone();
        change.write(&mut c);
        (c == *b).then_some(change)
    }

    fn write(&self, p: &mut LayerProps) {
        fn set<T: Clone>(to: &mut T, from: Option<&T>) {
            if let Some(v) = from {
                to.clone_from(v);
            }
        }
        set(&mut p.name, self.name.as_ref());
        set(&mut p.visible, self.visible.as_ref());
        set(&mut p.opacity, self.opacity.as_ref());
        set(&mut p.blend, self.blend.as_ref());
        set(&mut p.clipped, self.clipped.as_ref());
        set(&mut p.label, self.label.as_ref());
        set(&mut p.locks, self.locks.as_ref());
        set(&mut p.effects, self.effects.as_deref());
        set(&mut p.advanced, self.advanced.as_ref());
        if let Some((dx, dy)) = self.moved {
            p.offset = (p.offset.0 + dx, p.offset.1 + dy);
        }
        if let Some(kind) = self.kind.as_deref() {
            (p.kind, p.offset) = kind.clone();
        }
    }

    pub(super) fn put(&self, doc: &mut Document, id: LayerId) -> Result<(), String> {
        if let Some((dx, dy)) = self.moved {
            doc.translate_layer(id, dx, dy);
        }
        let layer = doc.layer_mut(id).ok_or("the layer is gone")?;
        if let Some(kind) = &self.kind {
            let same = std::mem::discriminant(&kind.0) == std::mem::discriminant(&layer.props.kind);
            if !same {
                return Err(format!(
                    "\u{201c}{}\u{201d} is another kind of layer",
                    layer.props.name
                ));
            }
        }
        let still = Self {
            moved: None,
            ..self.clone()
        };
        still.write(&mut layer.props);
        Ok(())
    }
}
