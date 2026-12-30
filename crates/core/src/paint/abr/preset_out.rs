//! One brush with all of its settings, as a brush file has them.

use super::names;
use super::tip_out::{Shelf, second, tip};
use crate::io::psd::for_brushes::{Desc, Val, blend_choice};
use crate::paint::preset::BrushPreset;
use crate::paint::{BrushSettings, Control, Mixing, Turning};

/// A setting with what drives it.
pub(super) fn driven(kind: i32, jitter: f32, least: f32, steps: f32) -> Val {
    Val::Obj(
        Desc::new("brVr")
            .with("bVTy", Val::Int(kind))
            .with("fStp", Val::Int(steps.round() as i32))
            .with("jitter", Val::percent(jitter * 100.0))
            .with("Mnm ", Val::percent(least * 100.0)),
    )
}

pub(super) fn still() -> Val {
    driven(0, 0.0, 0.0, 25.0)
}

fn kind(c: Control) -> i32 {
    match c {
        Control::Off => 0,
        Control::Fade => 1,
        Control::Pressure => 2,
        Control::Tilt => 3,
        Control::Wheel => 4,
        Control::Rotation => 8,
    }
}

fn turning(t: Turning) -> i32 {
    match t {
        Turning::Off => 0,
        Turning::Fade => 1,
        Turning::Pressure => 2,
        Turning::Tilt => 3,
        Turning::Wheel => 4,
        Turning::InitialDirection => 5,
        Turning::Direction => 6,
        Turning::InitialRotation => 7,
        Turning::Rotation => 8,
    }
}

fn percent(v: f32) -> Val {
    Val::percent(v * 100.0)
}

pub(super) fn preset(p: &BrushPreset, to: &mut Shelf) -> Desc {
    let b = &p.settings;
    let shape = tip(b, p.images.tip.as_ref(), &p.name, to);
    let d = Desc::new("brushPreset")
        .with("Nm  ", Val::text(&p.name))
        .with("Brsh", Val::Obj(shape));
    let d = scatter(dynamics(d, b), b);
    let other = second(&b.dual, p.images.dual.as_ref(), &p.name, to);
    let group = Desc::new("brushGroup").with("useBrushGroup", Val::Bool(false));
    let d = d
        .with("dualBrush", Val::Obj(other))
        .with("brushGroup", Val::Obj(group));
    let d = colors(paint(texture(d, p, to), b), b);
    let d = d
        .with("Wtdg", Val::Bool(b.wet_edges))
        .with("Nose", Val::Bool(b.noise))
        .with("Rpt ", Val::Bool(b.build_up))
        .with("useBrushSize", Val::Bool(true));
    pose(d, b).with("toolOptions", Val::Obj(tool(b, p.mixing.as_ref())))
}

fn dynamics(d: Desc, b: &BrushSettings) -> Desc {
    let y = &b.dynamics;
    let d = d.with("useTipDynamics", Val::Bool(y.shape_active()));
    if !y.shape_active() {
        return d;
    }
    let steps = y.fade_steps;
    let turn = turning(y.turning());
    // The least of these three stands beside them, not in them.
    d.with("flipX", Val::Bool(y.flip_x))
        .with("flipY", Val::Bool(y.flip_y))
        .with("brushProjection", Val::Bool(y.projection))
        .with("minimumDiameter", percent(y.size_min))
        .with("minimumRoundness", percent(y.roundness_min))
        .with("tiltScale", percent(y.tilt_scale))
        .with("szVr", driven(kind(y.size), y.size_jitter, 0.0, steps))
        .with("angleDynamics", driven(turn, y.angle_jitter, 0.0, steps))
        .with(
            "roundnessDynamics",
            driven(kind(y.roundness), y.roundness_jitter, 0.0, steps),
        )
}

fn scatter(d: Desc, b: &BrushSettings) -> Desc {
    let (s, steps) = (&b.scatter, b.dynamics.fade_steps);
    let on = s.amount > 0.0 || s.count > 1;
    let d = d.with("useScatter", Val::Bool(on));
    if !on {
        return d;
    }
    let count = driven(kind(s.count_control), s.count_jitter, 0.0, steps);
    // The spacing that counts is the tip's.
    d.with("Spcn", Val::percent(100.0))
        .with("Cnt ", Val::Num(f64::from(s.count)))
        .with("bothAxes", Val::Bool(s.both_axes))
        .with("countDynamics", count)
        .with(
            "scatterDynamics",
            driven(kind(s.control), s.amount, 0.0, steps),
        )
}

fn texture(d: Desc, p: &BrushPreset, to: &mut Shelf) -> Desc {
    let t = &p.settings.texture;
    let mask = p.images.texture.as_deref().filter(|_| t.enabled);
    let pattern = mask.and_then(|m| to.texture(m, &p.name));
    let d = d.with("useTexture", Val::Bool(pattern.is_some()));
    let Some((name, id)) = pattern else {
        return d;
    };
    let steps = p.settings.dynamics.fade_steps;
    let by = driven(kind(t.depth_control), t.depth_jitter, 0.0, steps);
    let pattern = Desc::new("Ptrn")
        .with("Nm  ", Val::Text(name))
        .with("Idnt", Val::Text(id));
    let whole = |v: f32| Val::Int(v.round() as i32);
    d.with("TxtC", Val::Bool(t.each_tip))
        .with("interpretation", Val::Bool(true))
        .with(
            "textureBlendMode",
            Val::pick("BlnM", names::of_meeting(t.mode)),
        )
        .with("textureDepth", percent(t.depth))
        .with("minimumDepth", percent(t.depth_min))
        .with("textureDepthDynamics", by)
        .with("Txtr", Val::Obj(pattern))
        .with("textureScale", Val::percent(t.scale))
        .with("InvT", Val::Bool(t.invert))
        .with("protectTexture", Val::Bool(p.settings.protect_texture))
        .with("textureBrightness", whole(t.brightness * 255.0))
        .with("textureContrast", whole(t.contrast * 100.0))
}

fn paint(d: Desc, b: &BrushSettings) -> Desc {
    let y = &b.dynamics;
    let d = d.with("usePaintDynamics", Val::Bool(y.transfer_active()));
    if !y.transfer_active() {
        return d;
    }
    let of = |c: Control, jitter, least| driven(kind(c), jitter, least, y.fade_steps);
    d.with("prVr", of(y.flow, y.flow_jitter, y.flow_min))
        .with("opVr", of(y.opacity, y.opacity_jitter, y.opacity_min))
        .with("wtVr", of(y.wet.control, y.wet.jitter, y.wet.least))
        .with("mxVr", of(y.mix.control, y.mix.jitter, y.mix.least))
}

fn colors(d: Desc, b: &BrushSettings) -> Desc {
    let c = &b.colour;
    let d = d.with("useColorDynamics", Val::Bool(c.is_active()));
    if !c.is_active() {
        return d;
    }
    let steps = b.dynamics.fade_steps;
    let own = driven(kind(c.control), c.foreground_background, 0.0, steps);
    d.with("clVr", own)
        .with("H   ", percent(c.hue))
        .with("Strt", percent(c.saturation))
        .with("Brgh", percent(c.brightness))
        .with("purity", percent(c.purity))
        .with("colorDynamicsPerTip", Val::Bool(!c.per_stroke))
}

fn pose(d: Desc, b: &BrushSettings) -> Desc {
    let p = &b.pose;
    let d = d.with("useBrushPose", Val::Bool(p.enabled));
    if !p.enabled {
        return d;
    }
    let whole = |v: f32| Val::Int(v.round() as i32);
    d.with("overridePoseAngle", Val::Bool(p.override_rotation))
        .with("overridePoseTiltX", Val::Bool(p.override_x))
        .with("overridePoseTiltY", Val::Bool(p.override_y))
        .with("overridePosePressure", Val::Bool(p.override_pressure))
        .with("brushPosePressure", percent(p.pressure))
        .with("brushPoseTiltX", whole(p.tilt_x * 100.0))
        .with("brushPoseTiltY", whole(p.tilt_y * 100.0))
        .with("brushPoseAngle", whole(p.rotation))
}

/// The options bar.
fn tool(b: &BrushSettings, mixing: Option<&Mixing>) -> Desc {
    let whole = |v: f32| Val::Int((v * 100.0).round() as i32);
    let d = Desc::new(if mixing.is_some() { "MixB" } else { "PbTl" })
        .with("brushPreset", Val::Bool(true))
        .with("flow", whole(mixing.map_or(b.flow, |m| m.flow)));
    let d = match mixing {
        Some(m) => d
            .with("wetness", whole(m.wet))
            .with("dryness", whole(m.load))
            .with("mix", whole(m.mix))
            .with("sampleAllLayers", Val::Bool(m.all_layers)),
        None => d,
    };
    d.with("Smoo", whole(b.smoothing))
        .with("Md  ", blend_choice(b.blend))
        .with("Opct", whole(b.opacity))
        .with("smoothing", Val::Bool(true))
        .with("smoothingValue", Val::Num(f64::from(b.smoothing) * 100.0))
        .with("smoothingRadiusMode", Val::Bool(b.smooth.pulled))
        .with("smoothingCatchup", Val::Bool(b.smooth.catch_up))
        .with("smoothingCatchupAtEnd", Val::Bool(b.smooth.at_end))
        .with("smoothingZoomCompensation", Val::Bool(b.smooth.zoom))
        .with("pressureSmoothing", Val::Bool(false))
        .with("usePressureOverridesSize", Val::Bool(b.pressure_size))
        .with("usePressureOverridesOpacity", Val::Bool(b.pressure_opacity))
        .with("useLegacy", Val::Bool(false))
}
