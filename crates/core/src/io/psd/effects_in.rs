//! Layer effects from PSD.

use ag_psd::psd::{
    GlowSource as PsdSource, GlowTechnique as PsdTechnique, LayerEffectInnerGlow,
    LayerEffectShadow, LayerEffectStroke, LayerEffectsInfo, LayerEffectsOuterGlow, StrokeFillType,
    StrokePosition as PsdPosition,
};

use super::Warnings;
use super::effects_in_more::{bevel, color_overlay, gradient_fill, gradient_overlay, satin};
use super::fx::{Notes, contour_in, length, unit};
use crate::doc::{
    Glow, GlowSource, GlowTechnique, LayerEffects, Light, Outline, Shadow, StrokeFill,
    StrokePosition,
};

/// Spread and choke come as a percentage of the size.
fn spread(value: Option<ag_psd::psd::UnitsValue>) -> f32 {
    value.map_or(0.0, |v| (v.value as f32).clamp(0.0, 100.0))
}

fn percent(value: Option<f64>) -> f32 {
    (value.unwrap_or(0.0) * 100.0).clamp(0.0, 100.0) as f32
}

/// A glow's range, 50 % when the file leaves it out.
fn range(value: Option<f64>) -> f32 {
    value.map_or(50.0, |v| (v * 100.0).clamp(1.0, 100.0) as f32)
}

fn shadow(n: &mut Notes, s: &LayerEffectShadow, light: Light) -> Shadow {
    Shadow {
        enabled: s.enabled != Some(false),
        blend: n.blend(s.blend_mode),
        color: n.color(s.color.as_ref()),
        opacity: unit(s.opacity, 1.0),
        angle: s.angle.map_or(light.angle, |a| a as f32),
        global_light: s.use_global_light == Some(true),
        distance: length(s.distance),
        spread: spread(s.choke),
        size: length(s.size),
        noise: 0.0,
        contour: contour_in(s.contour.as_ref()),
        anti_alias: s.antialiased == Some(true),
        knocked_out: s.layer_conceals != Some(false),
    }
}

fn outer_glow(n: &mut Notes, g: &LayerEffectsOuterGlow) -> Glow {
    Glow {
        enabled: g.enabled != Some(false),
        blend: n.blend(g.blend_mode),
        color: n.color(g.color.as_ref()),
        opacity: unit(g.opacity, 1.0),
        noise: percent(g.noise),
        spread: spread(g.choke),
        size: length(g.size),
        range: range(g.range),
        contour: contour_in(g.contour.as_ref()),
        anti_alias: g.antialiased == Some(true),
        ..Glow::default()
    }
}

fn inner_glow(n: &mut Notes, g: &LayerEffectInnerGlow) -> Glow {
    Glow {
        enabled: g.enabled != Some(false),
        blend: n.blend(g.blend_mode),
        color: n.color(g.color.as_ref()),
        opacity: unit(g.opacity, 1.0),
        noise: percent(g.noise),
        technique: match g.technique {
            Some(PsdTechnique::Precise) => GlowTechnique::Precise,
            _ => GlowTechnique::Softer,
        },
        source: match g.source {
            Some(PsdSource::Center) => GlowSource::Center,
            _ => GlowSource::Edge,
        },
        spread: spread(g.choke),
        size: length(g.size),
        range: range(g.range),
        contour: contour_in(g.contour.as_ref()),
        anti_alias: g.antialiased == Some(true),
        ..Glow::default()
    }
}

fn stroke(n: &mut Notes, s: &LayerEffectStroke) -> Outline {
    let fill = match s.fill_type {
        Some(StrokeFillType::Gradient) => match &s.gradient {
            Some(g) => {
                let e = &g.extra;
                let args = (
                    e.style,
                    e.angle,
                    e.scale,
                    e.reverse,
                    e.offset,
                    e.interpolation_method,
                );
                StrokeFill::Gradient(gradient_fill(n, Some(&g.gradient), args))
            }
            None => StrokeFill::Color,
        },
        _ => StrokeFill::Color,
    };
    Outline {
        enabled: s.enabled != Some(false),
        blend: n.blend(s.blend_mode),
        color: n.color(s.color.as_ref()),
        fill,
        opacity: unit(s.opacity, 1.0),
        size: length(s.size),
        position: match s.position {
            Some(PsdPosition::Inside) => StrokePosition::Inside,
            Some(PsdPosition::Center) => StrokePosition::Center,
            _ => StrokePosition::Outside,
        },
    }
}

/// `light` is the document-wide light direction.
pub fn effects(
    info: &LayerEffectsInfo,
    light: Light,
    layer: &str,
    warnings: &mut Warnings,
) -> LayerEffects {
    let mut n = Notes { layer, warnings };
    let list = |v: &Option<Vec<LayerEffectShadow>>| v.clone().unwrap_or_default();
    let mut fx = LayerEffects {
        drop_shadow: list(&info.drop_shadow)
            .iter()
            .map(|s| shadow(&mut n, s, light))
            .collect(),
        inner_shadow: list(&info.inner_shadow)
            .iter()
            .map(|s| shadow(&mut n, s, light))
            .collect(),
        outer_glow: info.outer_glow.as_ref().map(|g| outer_glow(&mut n, g)),
        inner_glow: info.inner_glow.as_ref().map(|g| inner_glow(&mut n, g)),
        bevel: info.bevel.as_ref().map(|b| bevel(&mut n, b, light)),
        satin: info.satin.as_ref().map(|s| satin(&mut n, s)),
        ..LayerEffects::default()
    };
    for s in info.solid_fill.iter().flatten() {
        fx.color_overlay.push(color_overlay(&mut n, s));
    }
    for g in info.gradient_overlay.iter().flatten() {
        fx.gradient_overlay.push(gradient_overlay(&mut n, g));
    }
    for s in info.stroke.iter().flatten() {
        fx.stroke.push(stroke(&mut n, s));
    }
    fx.hidden = info.disabled == Some(true);
    fx
}
