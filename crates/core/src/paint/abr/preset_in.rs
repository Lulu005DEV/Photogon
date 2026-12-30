//! One brush of a file, with all of its settings.

use ag_psd::descriptor::Descriptor;

use super::tip_in::{share, tip};
use super::{Pictures, names};
use crate::io::psd::for_brushes::blend_named;
use crate::io::psd::settings::{choice, inner, number, text, yes};
use crate::paint::preset::BrushPreset;
use crate::paint::{
    BrushImages, BrushSettings, ColourDynamics, Control, Driven, Dual, Dynamics, Mixing, Pose,
    Scatter, Smooth, Texture, TipKind, Turning,
};

/// A setting with what drives it: control, jitter, the least, and the steps
/// it fades over.
fn driven(d: &Descriptor, key: &str) -> (usize, f32, f32, Option<f32>) {
    let Some(v) = inner(d, key) else {
        return (0, 0.0, 0.0, None);
    };
    let kind = number(v, "bVTy").unwrap_or(0.0) as usize;
    let steps = number(v, "fStp").filter(|_| kind == 1).map(|s| s as f32);
    let jitter = share(v, "jitter").unwrap_or(0.0);
    let least = share(v, "Mnm ").unwrap_or(0.0).clamp(0.0, 1.0);
    (kind, jitter, least, steps)
}

fn control(kind: usize) -> Control {
    match kind {
        1 => Control::Fade,
        2 => Control::Pressure,
        3 => Control::Tilt,
        4 => Control::Wheel,
        7 | 8 => Control::Rotation,
        _ => Control::Off,
    }
}

fn on(d: &Descriptor, key: &str) -> bool {
    yes(d, key).unwrap_or(false)
}

pub(super) fn preset(d: &Descriptor, pictures: &Pictures, notes: &mut Vec<String>) -> BrushPreset {
    let name = names::readable(&text(d, "Nm  ").unwrap_or_default());
    let mut b = BrushSettings::default();
    let mut images = BrushImages::default();
    let mut missing = |what: &str| {
        notes.push(format!("{name}: its {what} is not in the file."));
    };
    match inner(d, "Brsh").map(|t| tip(t, &mut b, pictures)) {
        Some(Ok(mask)) => images.tip = mask,
        Some(Err(_)) => {
            b.tip = TipKind::Round;
            missing("tip picture");
        }
        None => {}
    }
    let mut steps = None;
    let mut uneven = false;
    let mut driven = |key: &str| {
        let (kind, jitter, least, fade) = driven(d, key);
        uneven |= steps.zip(fade).is_some_and(|(a, b): (f32, f32)| a != b);
        steps = steps.or(fade);
        (kind, jitter, least)
    };
    if on(d, "useTipDynamics") {
        let (size, size_jitter, _) = driven("szVr");
        let (angle, angle_jitter, _) = driven("angleDynamics");
        let (round, roundness_jitter, _) = driven("roundnessDynamics");
        b.dynamics = Dynamics {
            size: control(size),
            size_jitter: size_jitter.clamp(0.0, 1.0),
            size_min: share(d, "minimumDiameter").unwrap_or(0.0).clamp(0.0, 1.0),
            tilt_scale: share(d, "tiltScale").unwrap_or(2.0).clamp(0.0, 2.0),
            angle: TURNS.get(angle).copied().unwrap_or(Turning::Off),
            angle_jitter: angle_jitter.clamp(0.0, 1.0),
            roundness: control(round),
            roundness_jitter: roundness_jitter.clamp(0.0, 1.0),
            roundness_min: share(d, "minimumRoundness").unwrap_or(0.25).clamp(0.0, 1.0),
            flip_x: on(d, "flipX"),
            flip_y: on(d, "flipY"),
            projection: on(d, "brushProjection"),
            ..b.dynamics
        };
    }
    if on(d, "useScatter") {
        let (by, amount, _) = driven("scatterDynamics");
        let (count_by, count_jitter, _) = driven("countDynamics");
        b.scatter = Scatter {
            amount: amount.clamp(0.0, 10.0),
            both_axes: on(d, "bothAxes"),
            count: number(d, "Cnt ").unwrap_or(1.0).clamp(1.0, 16.0) as u8,
            control: control(by),
            count_control: control(count_by),
            count_jitter: count_jitter.clamp(0.0, 1.0),
        };
    }
    if on(d, "useTexture") {
        let (by, depth_jitter, _) = driven("textureDepthDynamics");
        let pattern = inner(d, "Txtr").and_then(|t| text(t, "Idnt"));
        let found = pattern.and_then(|id| pictures.textures.get(&id).cloned());
        if found.is_none() {
            missing("texture");
        }
        b.texture = Texture {
            enabled: found.is_some(),
            scale: number(d, "textureScale").unwrap_or(100.0) as f32,
            depth: share(d, "textureDepth").unwrap_or(1.0).clamp(0.0, 1.0),
            invert: on(d, "InvT"),
            mode: names::meeting(choice(d, "textureBlendMode").unwrap_or("Mltp")),
            brightness: number(d, "textureBrightness").unwrap_or(0.0) as f32 / 255.0,
            contrast: number(d, "textureContrast").unwrap_or(0.0) as f32 / 100.0,
            each_tip: on(d, "TxtC"),
            depth_jitter: depth_jitter.clamp(0.0, 1.0),
            depth_control: control(by),
            depth_min: share(d, "minimumDepth").unwrap_or(0.0).clamp(0.0, 1.0),
        };
        images.texture = found;
    }
    if on(d, "useColorDynamics") {
        let (by, foreground_background, _) = driven("clVr");
        let of = |key: &str| share(d, key).unwrap_or(0.0).clamp(-1.0, 1.0);
        b.colour = ColourDynamics {
            foreground_background: foreground_background.clamp(0.0, 1.0),
            hue: of("H   "),
            saturation: of("Strt"),
            brightness: of("Brgh"),
            purity: of("purity"),
            control: control(by),
            per_stroke: !on(d, "colorDynamicsPerTip"),
        };
    }
    if on(d, "usePaintDynamics") {
        let (flow, opacity) = (driven("prVr"), driven("opVr"));
        let whole = |v: (usize, f32, f32)| Driven {
            control: control(v.0),
            jitter: v.1.clamp(0.0, 1.0),
            least: v.2,
        };
        let (wet, mix) = (whole(driven("wtVr")), whole(driven("mxVr")));
        let (flow, opacity) = (whole(flow), whole(opacity));
        let y = &mut b.dynamics;
        (y.flow, y.flow_jitter, y.flow_min) = (flow.control, flow.jitter, flow.least);
        (y.opacity, y.opacity_jitter) = (opacity.control, opacity.jitter);
        y.opacity_min = opacity.least;
        (y.wet, y.mix) = (wet, mix);
    }
    if uneven {
        notes.push(format!(
            "{name}: all of its fades are as long as the first."
        ));
    }
    b.dynamics.fade_steps = steps.unwrap_or(25.0).clamp(1.0, 9999.0);
    if let Some(second) = inner(d, "dualBrush").filter(|s| on(s, "useDualBrush")) {
        let mut other = BrushSettings {
            hardness: Dual::default().hardness,
            ..BrushSettings::default()
        };
        let read = inner(second, "Brsh").map(|t| tip(t, &mut other, pictures));
        images.dual = read.and_then(Result::ok).flatten();
        let scattered = on(second, "useScatter");
        let (_, amount, _, _) = self::driven(second, "scatterDynamics");
        b.dual = Dual {
            enabled: true,
            size: other.size,
            hardness: other.hardness,
            spacing: other.spacing,
            scatter: if scattered {
                amount.clamp(0.0, 10.0)
            } else {
                0.0
            },
            both_axes: on(second, "bothAxes"),
            count: number(second, "Cnt ").unwrap_or(1.0).clamp(1.0, 16.0) as u8,
            flip: on(second, "Flip"),
            mode: names::meeting(choice(second, "BlnM").unwrap_or("Mltp")),
        };
    }
    if on(d, "useBrushPose") {
        let of = |key: &str| number(d, key).unwrap_or(0.0) as f32;
        b.pose = Pose {
            enabled: true,
            tilt_x: (of("brushPoseTiltX") / 100.0).clamp(-1.0, 1.0),
            tilt_y: (of("brushPoseTiltY") / 100.0).clamp(-1.0, 1.0),
            rotation: of("brushPoseAngle").rem_euclid(360.0),
            pressure: share(d, "brushPosePressure").unwrap_or(1.0).clamp(0.0, 1.0),
            override_x: on(d, "overridePoseTiltX"),
            override_y: on(d, "overridePoseTiltY"),
            override_rotation: on(d, "overridePoseAngle"),
            override_pressure: on(d, "overridePosePressure"),
        };
    }
    (b.wet_edges, b.noise) = (on(d, "Wtdg"), on(d, "Nose"));
    (b.build_up, b.protect_texture) = (on(d, "Rpt "), on(d, "protectTexture"));
    let mixing = inner(d, "toolOptions").and_then(|t| tool(t, &mut b));
    BrushPreset {
        name,
        folder: String::new(),
        settings: b,
        images,
        mixing,
    }
}

const TURNS: [Turning; 9] = [
    Turning::Off,
    Turning::Fade,
    Turning::Pressure,
    Turning::Tilt,
    Turning::Wheel,
    Turning::InitialDirection,
    Turning::Direction,
    Turning::InitialRotation,
    Turning::Rotation,
];

/// The options bar a brush was kept with; the mixture for a Mixer Brush.
fn tool(d: &Descriptor, b: &mut BrushSettings) -> Option<Mixing> {
    let part = |key: &str| share(d, key).map(|v| v.clamp(0.0, 1.0));
    b.opacity = part("Opct").unwrap_or(1.0);
    b.flow = part("flow").unwrap_or(1.0);
    b.blend = choice(d, "Md  ").and_then(blend_named).unwrap_or_default();
    b.pressure_size = on(d, "usePressureOverridesSize");
    b.pressure_opacity = on(d, "usePressureOverridesOpacity");
    if on(d, "smoothing") {
        b.smoothing = part("smoothingValue").unwrap_or(0.0);
    }
    let normal = Smooth::default();
    b.smooth = Smooth {
        pulled: on(d, "smoothingRadiusMode"),
        catch_up: yes(d, "smoothingCatchup").unwrap_or(normal.catch_up),
        at_end: on(d, "smoothingCatchupAtEnd"),
        zoom: yes(d, "smoothingZoomCompensation").unwrap_or(normal.zoom),
    };
    if d.class_id != "MixB" {
        return None;
    }
    let normal = Mixing::default();
    // The flow is the mixture's here, not the brush's.
    let flow = std::mem::replace(&mut b.flow, 1.0);
    Some(Mixing {
        wet: part("wetness").unwrap_or(normal.wet),
        load: part("dryness").unwrap_or(normal.load),
        mix: part("mix").unwrap_or(normal.mix),
        flow,
        all_layers: on(d, "sampleAllLayers"),
    })
}
