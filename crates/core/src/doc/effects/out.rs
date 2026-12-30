//! Layer styles made into layers of their own or into plain pixels.

use super::LayerEffects;
use crate::blend::BlendMode;
use crate::doc::{Advanced, Document, Knockout, Layer, LayerId, LayerKind};

/// Where an effect's layer goes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Below,
    /// Above the layer and clipped to it.
    Inside,
    Above,
}

struct Piece {
    name: &'static str,
    place: Place,
    blend: BlendMode,
    opacity: f32,
    /// Only this effect, plain and at full strength.
    only: LayerEffects,
}

/// The effects that are on, as pieces: those below, then those above from the
/// bottom up.
fn pieces(e: &LayerEffects) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut add = |name, place, look: (BlendMode, f32), put: &dyn Fn(&mut LayerEffects)| {
        let mut only = LayerEffects::default();
        put(&mut only);
        out.push(Piece {
            name,
            place,
            blend: look.0,
            opacity: look.1,
            only,
        });
    };
    /// The effect without its mode and opacity, which the layer gets.
    macro_rules! plain {
        ($effect:expr) => {{
            let mut plain = $effect.clone();
            (plain.blend, plain.opacity) = (BlendMode::Normal, 1.0);
            plain
        }};
    }
    use Place::{Above, Below, Inside};
    for s in e.drop_shadow.iter().rev().filter(|s| s.enabled) {
        let mut p = plain!(s);
        p.knocked_out = false;
        add("Drop Shadow", Below, (s.blend, s.opacity), &|e| {
            e.drop_shadow = vec![p.clone()];
        });
    }
    if let Some(g) = e.outer_glow.as_ref().filter(|g| g.enabled) {
        let p = plain!(g);
        add("Outer Glow", Below, (g.blend, g.opacity), &|e| {
            e.outer_glow = Some(p.clone());
        });
    }
    if let Some(o) = e.pattern_overlay.as_ref().filter(|o| o.enabled) {
        let p = plain!(o);
        add("Pattern Fill", Inside, (o.blend, o.opacity), &|e| {
            e.pattern_overlay = Some(p.clone());
        });
    }
    for o in e.gradient_overlay.iter().rev().filter(|o| o.enabled) {
        let p = plain!(o);
        add("Gradient Fill", Inside, (o.blend, o.opacity), &|e| {
            e.gradient_overlay = vec![p.clone()];
        });
    }
    for o in e.color_overlay.iter().rev().filter(|o| o.enabled) {
        let p = plain!(o);
        add("Color Fill", Inside, (o.blend, o.opacity), &|e| {
            e.color_overlay = vec![p.clone()];
        });
    }
    if let Some(s) = e.satin.as_ref().filter(|s| s.enabled) {
        let p = plain!(s);
        add("Satin", Inside, (s.blend, s.opacity), &|e| {
            e.satin = Some(p.clone());
        });
    }
    if let Some(g) = e.inner_glow.as_ref().filter(|g| g.enabled) {
        let p = plain!(g);
        add("Inner Glow", Inside, (g.blend, g.opacity), &|e| {
            e.inner_glow = Some(p.clone());
        });
    }
    for s in e.inner_shadow.iter().rev().filter(|s| s.enabled) {
        let p = plain!(s);
        add("Inner Shadow", Inside, (s.blend, s.opacity), &|e| {
            e.inner_shadow = vec![p.clone()];
        });
    }
    for s in e.stroke.iter().rev().filter(|s| s.enabled) {
        let p = plain!(s);
        add("Stroke", Above, (s.blend, s.opacity), &|e| {
            e.stroke = vec![p.clone()];
        });
    }
    if let Some(b) = e.bevel.as_ref().filter(|b| b.enabled) {
        let mut light = b.clone();
        (light.highlight_blend, light.highlight_opacity) = (BlendMode::Normal, 1.0);
        light.shadow_opacity = 0.0;
        let mut dark = b.clone();
        (dark.shadow_blend, dark.shadow_opacity) = (BlendMode::Normal, 1.0);
        dark.highlight_opacity = 0.0;
        let look = (b.shadow_blend, b.shadow_opacity);
        add("Bevel Shadows", Above, look, &|e| {
            e.bevel = Some(dark.clone())
        });
        let look = (b.highlight_blend, b.highlight_opacity);
        add("Bevel Highlights", Above, look, &|e| {
            e.bevel = Some(light.clone());
        });
    }
    out
}

impl Document {
    /// Layer Style > Create Layers: every effect of the layer that is on
    /// becomes a layer under or above it, with the effect's blend mode and
    /// opacity. Returns how many there are; the layer stays without its style.
    pub fn style_to_layers(&mut self, id: LayerId) -> usize {
        let Some(layer) = self.layer(id).filter(|l| l.props.effects.any_enabled()) else {
            return 0;
        };
        let (effects, props) = (layer.props.effects.clone(), layer.props.clone());
        let area = self.extent(id);
        let mut plain = self.clone();
        let pieces = pieces(&effects);
        let count = pieces.len();
        let mut made = Vec::new();
        for piece in pieces {
            if let Some(l) = plain.layer_mut(id) {
                l.props.effects = piece.only;
                (l.props.opacity, l.props.blend) = (1.0, BlendMode::Normal);
                (l.props.clipped, l.props.visible) = (false, true);
                l.props.advanced.fill = 0.0;
                l.props.advanced.knockout = Knockout::None;
            }
            let name = format!("{}'s {}", props.name, piece.name);
            let mut new = plain.rasterised(&[id], area, name);
            new.id = self.allocate_id();
            new.props.blend = piece.blend;
            new.props.opacity = piece.opacity * props.opacity;
            new.props.visible = props.visible;
            new.props.clipped = props.clipped || piece.place == Place::Inside;
            made.push((piece.place, new));
        }
        self.put_round(id, made);
        if let Some(l) = self.layer_mut(id) {
            l.props.effects = LayerEffects::default();
        }
        self.active = Some(id);
        count
    }

    /// Those below under the layer, then those clipped to it, then the rest.
    fn put_round(&mut self, id: LayerId, made: Vec<(Place, Layer)>) {
        let parent = self.parent_of(id);
        let at = |doc: &Self| doc.siblings(parent).iter().position(|&i| i == id);
        let mut above = 1;
        let (below, rest): (Vec<_>, Vec<_>) = made.into_iter().partition(|m| m.0 == Place::Below);
        let (inside, over): (Vec<_>, Vec<_>) = rest.into_iter().partition(|m| m.0 == Place::Inside);
        for (_, layer) in below {
            if let Some(i) = at(self) {
                self.insert_at(layer, parent, i);
            }
        }
        for (_, layer) in inside {
            if let Some(i) = at(self) {
                self.insert_at(layer, parent, i + above);
                above += 1;
            }
        }
        // What was clipped to the layer before stays with it.
        let list = self.siblings(parent);
        let clipped = |i: &&LayerId| self.layer(**i).is_some_and(|l| l.props.clipped);
        let start = at(self).map_or(0, |i| i + 1);
        let top = start + list[start..].iter().take_while(clipped).count();
        for (i, (_, layer)) in over.into_iter().enumerate() {
            self.insert_at(layer, parent, top + i);
        }
    }

    /// Rasterize > Layer Style: the style and the masks become part of the
    /// pixels. Opacity, blend mode and clipping stay.
    pub fn rasterize_style(&mut self, id: LayerId) -> bool {
        let Some(layer) = self.layer(id) else {
            return false;
        };
        let no_pixels = matches!(
            layer.props.kind,
            LayerKind::Group { .. } | LayerKind::Adjustment(_)
        );
        if no_pixels || !layer.props.effects.any_enabled() {
            return false;
        }
        let area = self.extent(id);
        let mut alone = self.clone();
        if let Some(l) = alone.layer_mut(id) {
            (l.props.opacity, l.props.blend) = (1.0, BlendMode::Normal);
            (l.props.clipped, l.props.visible) = (false, true);
        }
        let made = alone.rasterised(&[id], area, String::new());
        let Some(l) = self.layer_mut(id) else {
            return false;
        };
        l.pixels = made.pixels;
        l.mask = None;
        let p = &mut l.props;
        (p.offset, p.kind, p.vector_mask) = ((0, 0), LayerKind::Raster, None);
        (p.effects, p.advanced) = (LayerEffects::default(), Advanced::default());
        true
    }
}

#[cfg(test)]
#[path = "out_tests.rs"]
mod tests;
