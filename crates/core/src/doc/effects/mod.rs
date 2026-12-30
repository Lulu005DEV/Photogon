//! Layer styles: effects drawn from a layer's shape.

mod bevel;
mod contour;
mod contour_edit;
mod glow;
mod out;
mod overlay;
mod scale;
mod shadow;
mod stroke;
#[cfg(test)]
mod tests;

pub use bevel::{Bevel, BevelStyle, BevelTechnique, BevelTexture};
pub use contour::{Contour, PRESETS as CONTOUR_PRESETS};
pub use glow::{Glow, GlowSource, GlowTechnique, InnerGlow, OuterGlow};
pub use overlay::{ColorOverlay, GradientOverlay, PatternOverlay, Satin};
pub use shadow::{DropShadow, InnerShadow, Shadow};
pub use stroke::{Outline, StrokeFill, StrokePosition};

use crate::color::Rgba8;
use crate::fill::GradientFill;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};

pub(super) fn yes() -> bool {
    true
}

pub(super) fn no() -> bool {
    false
}

/// Largest effect size or distance, in pixels.
pub const MAX_EFFECT: f32 = 250.0;

/// 0.1.0 saved one effect, or `null`; 0.2 saves a list. Either reads.
fn one_or_many<'de, D, T>(d: D) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Shape<T> {
        Many(Vec<T>),
        One(T),
        None,
    }
    Ok(match Shape::<T>::deserialize(d)? {
        Shape::Many(list) => list,
        Shape::One(one) => vec![one],
        Shape::None => Vec::new(),
    })
}

/// Everything a layer's style can hold. Drop shadows, inner shadows, colour
/// and gradient overlays and strokes can have several copies, as in
/// Photoshop; the rest are single. Effects draw from the bottom: drop shadows,
/// outer glow, outer bevel, the layer, then inner shadows, inner glow, bevel,
/// satin, overlays and strokes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LayerEffects {
    #[serde(default, deserialize_with = "one_or_many")]
    pub drop_shadow: Vec<DropShadow>,
    #[serde(default, deserialize_with = "one_or_many")]
    pub inner_shadow: Vec<InnerShadow>,
    #[serde(default)]
    pub outer_glow: Option<OuterGlow>,
    #[serde(default)]
    pub inner_glow: Option<InnerGlow>,
    #[serde(default)]
    pub bevel: Option<Bevel>,
    #[serde(default)]
    pub satin: Option<Satin>,
    #[serde(default, deserialize_with = "one_or_many")]
    pub color_overlay: Vec<ColorOverlay>,
    #[serde(default, deserialize_with = "one_or_many")]
    pub gradient_overlay: Vec<GradientOverlay>,
    #[serde(default)]
    pub pattern_overlay: Option<PatternOverlay>,
    #[serde(default, deserialize_with = "one_or_many")]
    pub stroke: Vec<Outline>,
    /// Every effect is switched off together, each keeping its own switch.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
}

impl LayerEffects {
    /// No effect of any kind (switched off ones still count).
    pub fn is_empty(&self) -> bool {
        self.count() == 0
    }

    /// Whether anything is switched on.
    pub fn any_enabled(&self) -> bool {
        if self.hidden {
            return false;
        }
        self.drop_shadow.iter().any(|e| e.enabled)
            || self.inner_shadow.iter().any(|e| e.enabled)
            || self.outer_glow.as_ref().is_some_and(|e| e.enabled)
            || self.inner_glow.as_ref().is_some_and(|e| e.enabled)
            || self.bevel.as_ref().is_some_and(|e| e.enabled)
            || self.satin.as_ref().is_some_and(|e| e.enabled)
            || self.color_overlay.iter().any(|e| e.enabled)
            || self.gradient_overlay.iter().any(|e| e.enabled)
            || self.pattern_overlay.as_ref().is_some_and(|e| e.enabled)
            || self.stroke.iter().any(|e| e.enabled)
    }

    /// How many effects there are, switched off or not.
    pub fn count(&self) -> usize {
        self.drop_shadow.len()
            + self.inner_shadow.len()
            + usize::from(self.outer_glow.is_some())
            + usize::from(self.inner_glow.is_some())
            + usize::from(self.bevel.is_some())
            + usize::from(self.satin.is_some())
            + self.color_overlay.len()
            + self.gradient_overlay.len()
            + usize::from(self.pattern_overlay.is_some())
            + self.stroke.len()
    }

    /// Switches every effect on or off.
    pub fn set_enabled(&mut self, on: bool) {
        self.drop_shadow.iter_mut().for_each(|e| e.enabled = on);
        self.inner_shadow.iter_mut().for_each(|e| e.enabled = on);
        self.outer_glow.iter_mut().for_each(|e| e.enabled = on);
        self.inner_glow.iter_mut().for_each(|e| e.enabled = on);
        self.bevel.iter_mut().for_each(|e| e.enabled = on);
        self.satin.iter_mut().for_each(|e| e.enabled = on);
        self.color_overlay.iter_mut().for_each(|e| e.enabled = on);
        self.gradient_overlay
            .iter_mut()
            .for_each(|e| e.enabled = on);
        self.pattern_overlay.iter_mut().for_each(|e| e.enabled = on);
        self.stroke.iter_mut().for_each(|e| e.enabled = on);
    }

    /// Rewrites every colour the style holds, gradient stops included.
    pub fn recolor(&mut self, f: &impl Fn(Rgba8) -> Rgba8) {
        let ramp =
            |g: &mut GradientFill| g.ramp.stops.iter_mut().for_each(|s| s.color = f(s.color));
        for s in self.drop_shadow.iter_mut().chain(&mut self.inner_shadow) {
            s.color = f(s.color);
        }
        for g in self.outer_glow.iter_mut().chain(&mut self.inner_glow) {
            g.color = f(g.color);
            g.gradient.iter_mut().for_each(ramp);
        }
        if let Some(b) = &mut self.bevel {
            b.highlight_color = f(b.highlight_color);
            b.shadow_color = f(b.shadow_color);
        }
        if let Some(s) = &mut self.satin {
            s.color = f(s.color);
        }
        self.color_overlay
            .iter_mut()
            .for_each(|o| o.color = f(o.color));
        self.gradient_overlay
            .iter_mut()
            .for_each(|o| ramp(&mut o.gradient));
        for line in &mut self.stroke {
            line.color = f(line.color);
            if let StrokeFill::Gradient(g) = &mut line.fill {
                ramp(g);
            }
        }
    }

    /// How far outside the layer's own pixels the effects can reach.
    pub fn margin(&self) -> i32 {
        if self.hidden {
            return 0;
        }
        let reach = |v: f32| v.clamp(0.0, MAX_EFFECT);
        let wide = |size: f32, spread: f32| reach(size) * (1.5 + spread.clamp(0.0, 100.0) / 100.0);
        let mut widest = 0.0f32;
        for s in self.drop_shadow.iter().filter(|s| s.enabled) {
            widest = widest.max(reach(s.distance) + wide(s.size, s.spread));
        }
        if let Some(g) = self.outer_glow.as_ref().filter(|g| g.enabled) {
            widest = widest.max(wide(g.size, g.spread));
        }
        // Inner effects stay inside the layer but blur from what lies beyond
        // its edge, so they need that much context too.
        for s in self.inner_shadow.iter().filter(|s| s.enabled) {
            widest = widest.max(reach(s.distance) + wide(s.size, s.spread));
        }
        if let Some(g) = self.inner_glow.as_ref().filter(|g| g.enabled) {
            widest = widest.max(wide(g.size, g.spread));
        }
        if let Some(s) = self.satin.as_ref().filter(|s| s.enabled) {
            widest = widest.max(reach(s.distance) + wide(s.size, 0.0));
        }
        if let Some(b) = self.bevel.as_ref().filter(|b| b.enabled) {
            widest = widest.max(reach(b.size) * 2.0 + reach(b.soften));
        }
        for s in self.stroke.iter().filter(|s| s.enabled) {
            widest = widest.max(reach(s.size));
        }
        if widest > 0.0 {
            widest.ceil() as i32 + 2
        } else {
            0
        }
    }
}
