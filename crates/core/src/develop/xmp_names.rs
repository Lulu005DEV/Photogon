//! Which of Adobe's published Camera Raw names (the XMP Specification's
//! "Camera Raw namespace" and what its programs write) stands for which
//! setting. Only those that mean the same are here.

use super::knobs::KNOBS;
use super::settings::Develop;

const COLORS: [&str; 8] = [
    "Red", "Orange", "Yellow", "Green", "Aqua", "Blue", "Purple", "Magenta",
];

/// Every setting that is one number, with its name.
pub fn numbers(d: &mut Develop) -> Vec<(String, &mut f32)> {
    let mut out: Vec<(String, &mut f32)> = Vec::new();
    for (k, v) in KNOBS.iter().zip(&mut d.knobs.0) {
        if !k.xmp.is_empty() {
            out.push((k.xmp.into(), v));
        }
    }
    let part = ["Hue", "Saturation", "Luminance"];
    for (color, own) in COLORS.iter().zip(&mut d.mixer) {
        for (what, v) in part.iter().zip(own) {
            out.push((format!("{what}Adjustment{color}"), v));
        }
    }
    let c = &mut d.curve;
    let [high, light, dark, shadow] = &mut c.regions;
    let [s0, s1, s2] = &mut c.splits;
    let g = &mut d.grading;
    let [gs, gm, gh, gg] = &mut g.wheels;
    let [sa, sr, sd, sm] = &mut d.sharpen;
    let [n0, n1, n2, n3, n4, n5] = &mut d.noise;
    let [v0, v1, v2, v3, v4] = &mut d.vignette;
    let [g0, g1, g2] = &mut d.grain;
    let o = &mut d.optics;
    let [p0, p1] = &mut o.purple_hues;
    let [q0, q1] = &mut o.green_hues;
    let e = &mut d.geometry;
    let [ex, ey] = &mut e.shift;
    let [c0, c1, c2, c3, c4, c5, c6] = &mut d.calibration;
    let rest: Vec<(&str, &mut f32)> = vec![
        ("ParametricHighlights", high),
        ("ParametricLights", light),
        ("ParametricDarks", dark),
        ("ParametricShadows", shadow),
        ("ParametricShadowSplit", s0),
        ("ParametricMidtoneSplit", s1),
        ("ParametricHighlightSplit", s2),
        ("SplitToningShadowHue", &mut gs.hue),
        ("SplitToningShadowSaturation", &mut gs.saturation),
        ("ColorGradeShadowLum", &mut gs.luminance),
        ("ColorGradeMidtoneHue", &mut gm.hue),
        ("ColorGradeMidtoneSat", &mut gm.saturation),
        ("ColorGradeMidtoneLum", &mut gm.luminance),
        ("SplitToningHighlightHue", &mut gh.hue),
        ("SplitToningHighlightSaturation", &mut gh.saturation),
        ("ColorGradeHighlightLum", &mut gh.luminance),
        ("ColorGradeGlobalHue", &mut gg.hue),
        ("ColorGradeGlobalSat", &mut gg.saturation),
        ("ColorGradeGlobalLum", &mut gg.luminance),
        ("ColorGradeBlending", &mut g.blending),
        ("SplitToningBalance", &mut g.balance),
        ("Sharpness", sa),
        ("SharpenRadius", sr),
        ("SharpenDetail", sd),
        ("SharpenEdgeMasking", sm),
        ("LuminanceSmoothing", n0),
        ("LuminanceNoiseReductionDetail", n1),
        ("LuminanceNoiseReductionContrast", n2),
        ("ColorNoiseReduction", n3),
        ("ColorNoiseReductionDetail", n4),
        ("ColorNoiseReductionSmoothness", n5),
        ("PostCropVignetteAmount", v0),
        ("PostCropVignetteMidpoint", v1),
        ("PostCropVignetteRoundness", v2),
        ("PostCropVignetteFeather", v3),
        ("PostCropVignetteHighlightContrast", v4),
        ("GrainAmount", g0),
        ("GrainSize", g1),
        ("GrainFrequency", g2),
        ("LensManualDistortionAmount", &mut o.distortion),
        ("VignetteAmount", &mut o.vignette),
        ("VignetteMidpoint", &mut o.midpoint),
        ("DefringePurpleAmount", &mut o.purple),
        ("DefringePurpleHueLo", p0),
        ("DefringePurpleHueHi", p1),
        ("DefringeGreenAmount", &mut o.green),
        ("DefringeGreenHueLo", q0),
        ("DefringeGreenHueHi", q1),
        ("PerspectiveVertical", &mut e.vertical),
        ("PerspectiveHorizontal", &mut e.horizontal),
        ("PerspectiveRotate", &mut e.rotate),
        ("PerspectiveAspect", &mut e.aspect),
        ("PerspectiveScale", &mut e.scale),
        ("PerspectiveX", ex),
        ("PerspectiveY", ey),
        ("ShadowTint", c0),
        ("RedHue", c1),
        ("RedSaturation", c2),
        ("GreenHue", c3),
        ("GreenSaturation", c4),
        ("BlueHue", c5),
        ("BlueSaturation", c6),
    ];
    out.extend(rest.into_iter().map(|(n, v)| (n.to_owned(), v)));
    out
}
