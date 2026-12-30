//! Layer styles that grow or shrink with the picture.

use super::{LayerEffects, MAX_EFFECT, StrokeFill};
use crate::doc::{Document, LayerKind};
use crate::fill::Fill;

impl LayerEffects {
    /// Multiplies every length by `by`. Angles, opacities and the percentages
    /// of spread and contour stay.
    pub fn scale(&mut self, by: f32) {
        let s = |v: &mut f32| *v = (*v * by).clamp(0.0, MAX_EFFECT);
        for d in self.drop_shadow.iter_mut().chain(&mut self.inner_shadow) {
            s(&mut d.distance);
            s(&mut d.size);
        }
        for g in self.outer_glow.iter_mut().chain(&mut self.inner_glow) {
            s(&mut g.size);
        }
        if let Some(b) = &mut self.bevel {
            s(&mut b.size);
            s(&mut b.soften);
            if let Some(t) = &mut b.texture {
                t.pattern.scale *= by;
            }
        }
        if let Some(t) = &mut self.satin {
            s(&mut t.distance);
            s(&mut t.size);
        }
        if let Some(p) = &mut self.pattern_overlay {
            p.pattern.scale *= by;
        }
        for line in &mut self.stroke {
            s(&mut line.size);
            if let StrokeFill::Pattern(p) = &mut line.fill {
                p.scale *= by;
            }
        }
    }
}

impl Document {
    /// Scales the styles of every layer, and the patterns of fill layers.
    pub fn scale_styles(&mut self, by: f32) {
        for layer in self.layers.values_mut() {
            layer.props.effects.scale(by);
            if let LayerKind::Fill(fill) = &mut layer.props.kind
                && let Fill::Pattern(p) = fill.as_mut()
            {
                p.scale *= by;
            }
        }
    }
}
