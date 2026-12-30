//! 0.3 Phase 19.2: brushes written to an .abr file and read again.

#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use photogon_core::blend::BlendMode;
use photogon_core::paint::abr::{read_abr, write_abr};
use photogon_core::paint::preset::BrushPreset;
use photogon_core::paint::tips::Bundle;
use photogon_core::paint::{
    BrushImages, BrushSettings, ColourDynamics, Control, Driven, Dual, Dynamics, Mask, Meeting,
    Mixing, Pose, Scatter, Smooth, Texture, TipKind, Turning,
};

/// Everything a brush file can hold, with numbers that survive percents.
fn full() -> BrushSettings {
    BrushSettings {
        size: 87.0,
        spacing: 0.35,
        angle: 30.0,
        roundness: 0.4,
        flip_x: true,
        tip: TipKind::Sampled,
        opacity: 0.6,
        flow: 0.25,
        blend: BlendMode::Multiply,
        smoothing: 0.4,
        smooth: Smooth {
            pulled: true,
            at_end: true,
            ..Smooth::default()
        },
        build_up: true,
        noise: true,
        wet_edges: true,
        pressure_size: true,
        scatter: Scatter {
            amount: 2.5,
            both_axes: true,
            count: 4,
            control: Control::Tilt,
            count_control: Control::Wheel,
            count_jitter: 0.5,
        },
        texture: Texture {
            enabled: true,
            scale: 55.0,
            depth: 0.7,
            invert: true,
            mode: Meeting::HardMix,
            brightness: 51.0 / 255.0,
            contrast: 0.2,
            each_tip: true,
            depth_jitter: 0.3,
            depth_control: Control::Pressure,
            depth_min: 0.1,
        },
        dual: Dual {
            enabled: true,
            size: 33.0,
            spacing: 0.9,
            scatter: 1.5,
            both_axes: false,
            count: 2,
            flip: true,
            mode: Meeting::ColorBurn,
            ..Dual::default()
        },
        dynamics: Dynamics {
            size: Control::Fade,
            size_jitter: 0.2,
            size_min: 0.1,
            angle: Turning::InitialDirection,
            angle_jitter: 0.15,
            roundness: Control::Rotation,
            roundness_jitter: 0.5,
            roundness_min: 0.35,
            tilt_scale: 1.5,
            projection: true,
            flip_y: true,
            fade_steps: 120.0,
            flow: Control::Pressure,
            flow_jitter: 0.1,
            flow_min: 0.2,
            opacity: Control::Wheel,
            opacity_jitter: 0.4,
            opacity_min: 0.3,
            wet: Driven {
                control: Control::Tilt,
                jitter: 0.6,
                least: 0.2,
            },
            ..Dynamics::default()
        },
        colour: ColourDynamics {
            foreground_background: 0.5,
            hue: 0.1,
            saturation: 0.2,
            brightness: 0.3,
            purity: -0.4,
            control: Control::Fade,
            per_stroke: true,
        },
        pose: Pose {
            enabled: true,
            tilt_x: -0.5,
            tilt_y: 0.25,
            rotation: 90.0,
            pressure: 0.8,
            override_x: true,
            override_rotation: true,
            ..Pose::default()
        },
        ..BrushSettings::default()
    }
}

fn mask(w: u32, h: u32, k: u32) -> Arc<Mask> {
    let data = (0..w * h).map(|i| ((i * k) % 256) as u8).collect();
    Arc::new(Mask::new(w, h, data).unwrap())
}

fn preset(name: &str, folder: &str, settings: BrushSettings, images: BrushImages) -> BrushPreset {
    BrushPreset {
        name: name.into(),
        folder: folder.into(),
        settings,
        images,
        mixing: None,
    }
}

/// The two as text with their numbers rounded, as percents lose the last bit.
fn alike(a: &BrushSettings, b: &BrushSettings) {
    let text = |b: &BrushSettings| {
        let mut v = serde_json::to_value(b).unwrap();
        round(&mut v);
        serde_json::to_string_pretty(&v).unwrap()
    };
    let (a, b) = (text(a), text(b));
    let lines = a.lines().zip(b.lines()).enumerate();
    let differ: Vec<_> = lines.filter(|(_, (a, b))| a != b).collect();
    assert!(differ.is_empty(), "{differ:#?}");
}

fn round(v: &mut serde_json::Value) {
    match v {
        serde_json::Value::Number(n) => {
            let r = (n.as_f64().unwrap() * 1000.0).round() / 1000.0;
            *v = serde_json::json!(r + 0.0);
        }
        serde_json::Value::Object(o) => o.values_mut().for_each(round),
        _ => {}
    }
}

#[test]
fn every_setting_comes_back() {
    let images = BrushImages {
        tip: Some(mask(20, 13, 7)),
        texture: Some(mask(16, 8, 11)),
        dual: Some(mask(9, 9, 5)),
    };
    let one = preset("Dry & wild", "Rough", full(), images.clone());
    let bytes = write_abr(&[one]);
    let file = read_abr(&bytes, "x").unwrap();
    assert!(file.notes.is_empty(), "{:?}", file.notes);
    let back = &file.brushes[0];
    assert_eq!(
        (back.name.as_str(), back.folder.as_str()),
        ("Dry & wild", "Rough")
    );
    alike(&back.settings, &full());
    assert_eq!(back.images.tip, images.tip);
    assert_eq!(back.images.texture, images.texture);
    assert_eq!(back.images.dual, images.dual);
}

#[test]
fn folders_bristles_and_a_mixture_come_back_and_shared_pictures_are_kept_once() {
    let shared = BrushImages {
        tip: Some(mask(300, 300, 13)),
        ..BrushImages::default()
    };
    let picture = BrushSettings {
        tip: TipKind::Sampled,
        ..BrushSettings::default()
    };
    let mut hair = BrushSettings {
        tip: TipKind::Bristle,
        ..BrushSettings::default()
    };
    hair.bristle.shape = Bundle::FlatFan;
    let mut wet = preset("Wet", "", picture, shared.clone());
    let mixing = Mixing {
        wet: 0.3,
        load: 0.6,
        mix: 0.2,
        flow: 0.9,
        all_layers: true,
    };
    wet.mixing = Some(mixing);
    let all = [
        wet,
        preset("A", "One", picture, shared.clone()),
        preset("B", "One", hair, BrushImages::default()),
        preset("C", "Two", BrushSettings::default(), BrushImages::default()),
    ];
    let bytes = write_abr(&all);
    let once = write_abr(&all[1..2]).len();
    assert!(bytes.len() < once * 3 / 2, "{} {once}", bytes.len());
    let back = read_abr(&bytes, "x").unwrap().brushes;
    let folders: Vec<&str> = back.iter().map(|b| b.folder.as_str()).collect();
    assert_eq!(folders, ["", "One", "One", "Two"]);
    let m = back[0].mixing.unwrap();
    assert!((m.wet - 0.3).abs() < 1e-3 && (m.load - 0.6).abs() < 1e-3);
    assert!((m.flow - 0.9).abs() < 1e-3 && m.all_layers);
    alike(&back[2].settings, &hair);
    assert_eq!(back[1].mixing, None);
}

#[test]
fn a_file_cut_anywhere_is_no_panic() {
    let images = BrushImages {
        tip: Some(mask(20, 13, 7)),
        texture: Some(mask(16, 8, 11)),
        dual: Some(mask(9, 9, 5)),
    };
    let bytes = write_abr(&[preset("Cut", "F", full(), images)]);
    for n in (0..bytes.len()).step_by(7) {
        let _ = read_abr(&bytes[..n], "x");
    }
    // And with single bytes gone wrong.
    for n in (0..bytes.len()).step_by(5) {
        let mut bad = bytes.clone();
        bad[n] ^= 0x91;
        let _ = read_abr(&bad, "x");
    }
}
