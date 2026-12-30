//! Bevel, satin, colour overlay and gradient overlay from PSD.

use ag_psd::psd::{
    BevelDirection, BevelStyle as PsdStyle, BevelTechnique as PsdTechnique, EffectGradient,
    GradientStyle, InterpolationMethod, LayerEffectBevel, LayerEffectGradientOverlay,
    LayerEffectSatin, LayerEffectSolidFill, PointF,
};

use super::blend::from_name;
use super::fx::{Notes, contour_in, length, unit};
use super::gradient::ramp_in;
use crate::doc::{Bevel, BevelStyle, BevelTechnique, ColorOverlay, GradientOverlay, Light, Satin};
use crate::fill::GradientFill;
use crate::paint::gradient::GradientShape;

type Args = (
    Option<GradientStyle>,
    Option<f64>,
    Option<f64>,
    Option<bool>,
    Option<PointF>,
    Option<InterpolationMethod>,
);

/// A gradient with its placement: style, angle, scale, reverse, offset and
/// method.
pub fn gradient_fill(n: &mut Notes, g: Option<&EffectGradient>, args: Args) -> GradientFill {
    let (style, angle, scale, reverse, offset, method) = args;
    GradientFill {
        ramp: ramp_in(n, g, method),
        shape: match style {
            Some(GradientStyle::Radial) => GradientShape::Radial,
            Some(GradientStyle::Angle) => GradientShape::Angle,
            Some(GradientStyle::Reflected) => GradientShape::Reflected,
            Some(GradientStyle::Diamond) => GradientShape::Diamond,
            _ => GradientShape::Linear,
        },
        angle: angle.map_or(90.0, |a| a as f32),
        scale: scale
            .map_or(100.0, |s| (s * 100.0) as f32)
            .clamp(10.0, 150.0),
        reverse: reverse == Some(true),
        offset: offset.map_or((0.0, 0.0), |p| ((p.x * 100.0) as f32, (p.y * 100.0) as f32)),
        dither: false,
    }
}

pub fn color_overlay(n: &mut Notes, s: &LayerEffectSolidFill) -> ColorOverlay {
    ColorOverlay {
        enabled: s.enabled != Some(false),
        blend: n.blend(s.blend_mode),
        color: n.color(s.color.as_ref()),
        opacity: unit(s.opacity, 1.0),
    }
}

pub fn gradient_overlay(n: &mut Notes, g: &LayerEffectGradientOverlay) -> GradientOverlay {
    let args = (
        g.gradient_type,
        g.angle,
        g.scale,
        g.reverse,
        g.offset,
        g.interpolation_method,
    );
    let blend = g.blend_mode.as_deref().and_then(from_name);
    GradientOverlay {
        enabled: g.enabled != Some(false),
        blend: blend.unwrap_or_default(),
        gradient: gradient_fill(n, g.gradient.as_ref(), args),
        opacity: unit(g.opacity, 1.0),
    }
}

pub fn satin(n: &mut Notes, s: &LayerEffectSatin) -> Satin {
    Satin {
        enabled: s.enabled != Some(false),
        blend: n.blend(s.blend_mode),
        color: n.color(s.color.as_ref()),
        opacity: unit(s.opacity, 1.0),
        angle: s.angle.map_or(19.0, |a| a as f32),
        global_light: false,
        distance: length(s.distance),
        size: length(s.size),
        invert: s.invert == Some(true),
        contour: contour_in(s.contour.as_ref()),
        anti_alias: s.antialiased == Some(true),
    }
}

pub fn bevel(n: &mut Notes, b: &LayerEffectBevel, light: Light) -> Bevel {
    let style = match b.style {
        Some(PsdStyle::OuterBevel) => BevelStyle::Outer,
        Some(PsdStyle::Emboss) => BevelStyle::Emboss,
        Some(PsdStyle::PillowEmboss) => BevelStyle::Pillow,
        Some(PsdStyle::StrokeEmboss) => BevelStyle::Stroke,
        _ => BevelStyle::Inner,
    };
    Bevel {
        enabled: b.enabled != Some(false),
        style,
        technique: match b.technique {
            Some(PsdTechnique::ChiselHard) => BevelTechnique::ChiselHard,
            Some(PsdTechnique::ChiselSoft) => BevelTechnique::ChiselSoft,
            _ => BevelTechnique::Smooth,
        },
        up: b.direction != Some(BevelDirection::Down),
        depth: (b.strength.unwrap_or(1.0) * 100.0).clamp(0.0, 1000.0) as f32,
        size: length(b.size),
        soften: length(b.soften),
        angle: b.angle.map_or(light.angle, |a| a as f32),
        global_light: b.use_global_light == Some(true),
        altitude: b.altitude.map_or(light.altitude, |a| a as f32),
        contour: contour_in(b.contour.as_ref()),
        contour_on: b.use_shape == Some(true),
        gloss_anti_alias: b.antialias_gloss == Some(true),
        highlight_blend: n.blend(b.highlight_blend_mode),
        highlight_color: n.color(b.highlight_color.as_ref()),
        highlight_opacity: unit(b.highlight_opacity, 0.75),
        shadow_blend: n.blend(b.shadow_blend_mode),
        shadow_color: n.color(b.shadow_color.as_ref()),
        shadow_opacity: unit(b.shadow_opacity, 0.75),
        ..Bevel::default()
    }
}
