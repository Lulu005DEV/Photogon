//! The parts of layer styles `ag-psd` leaves out: patterns, gradient glows,
//! an outer glow's technique, noise in shadows and the finer settings of a
//! bevel. Read from the settings themselves.

use ag_psd::psd::{LayerEffectsInfo, StrokeFillType};

use super::fx::{Notes, unit};
use super::patterns_in::Patterns;
use super::settings::{choice, contour, copies, effects, gradient, inner, number, pattern, yes};
use crate::doc::{
    BevelTexture, Contour, Glow, GlowTechnique, LayerEffects, PatternOverlay, StrokeFill,
};

/// The contour with its smooth points, which `ag-psd` does not tell.
fn shaped(own: &mut Contour, d: &ag_psd::descriptor::Descriptor, key: &str) {
    if let Some(c) = contour(d, key) {
        *own = c;
    }
}

fn glow(n: &mut Notes, d: &ag_psd::descriptor::Descriptor, g: &mut Glow) {
    shaped(&mut g.contour, d, "TrnS");
    if choice(d, "GlwT") == Some("PrBL") {
        g.technique = GlowTechnique::Precise;
    }
    if let Some(fill) = gradient(n, d) {
        g.gradient = Some(fill);
    }
}

/// Adds to `fx`, which came from `info`, what the block (`lfx2`) says beyond
/// it.
pub fn complete(
    n: &mut Notes,
    fx: &mut LayerEffects,
    info: &LayerEffectsInfo,
    block: &[u8],
    patterns: &Patterns,
) {
    let Some(all) = effects(block) else {
        return;
    };
    let noise = |d: &_| number(d, "Nose").unwrap_or(0.0).clamp(0.0, 100.0) as f32;
    let drops = copies(&all, "dropShadowMulti", "DrSh");
    for (s, d) in fx.drop_shadow.iter_mut().zip(drops) {
        s.noise = noise(d);
        shaped(&mut s.contour, d, "TrnS");
    }
    let inners = copies(&all, "innerShadowMulti", "IrSh");
    for (s, d) in fx.inner_shadow.iter_mut().zip(inners) {
        s.noise = noise(d);
        shaped(&mut s.contour, d, "TrnS");
    }
    if let (Some(g), Some(d)) = (&mut fx.outer_glow, inner(&all, "OrGl")) {
        glow(n, d, g);
    }
    if let (Some(g), Some(d)) = (&mut fx.inner_glow, inner(&all, "IrGl")) {
        glow(n, d, g);
    }
    if let (Some(s), Some(d)) = (&mut fx.satin, inner(&all, "ChFX")) {
        shaped(&mut s.contour, d, "MpgS");
    }
    if let (Some(p), Some(d)) = (&info.pattern_overlay, inner(&all, "patternFill"))
        && let Some(fill) = pattern(n, patterns, d, "Algn")
    {
        fx.pattern_overlay = Some(PatternOverlay {
            enabled: p.enabled != Some(false),
            blend: n.blend(p.blend_mode),
            pattern: fill,
            opacity: unit(p.opacity, 1.0),
        });
    }
    let lines = copies(&all, "frameFXMulti", "FrFX");
    let own = info.stroke.iter().flatten();
    for ((line, s), d) in fx.stroke.iter_mut().zip(own).zip(lines) {
        if matches!(s.fill_type, Some(StrokeFillType::Pattern))
            && let Some(fill) = pattern(n, patterns, d, "Lnkd")
        {
            line.fill = StrokeFill::Pattern(fill);
        }
    }
    if let (Some(b), Some(d)) = (&mut fx.bevel, inner(&all, "ebbl")) {
        // `ag-psd` gives the gloss contour as the contour.
        b.gloss = contour(d, "TrnS").unwrap_or_else(Contour::linear);
        b.contour = contour(d, "MpgS").unwrap_or_else(Contour::linear);
        b.contour_range = number(d, "Inpr").unwrap_or(50.0) as f32;
        b.contour_anti_alias = yes(d, "AntA") == Some(true);
        if yes(d, "useTexture") == Some(true)
            && let Some(fill) = pattern(n, patterns, d, "Algn")
        {
            b.texture = Some(BevelTexture {
                enabled: true,
                pattern: fill,
                depth: number(d, "textureDepth").unwrap_or(100.0) as f32,
                invert: yes(d, "InvT") == Some(true),
            });
        }
    }
}
