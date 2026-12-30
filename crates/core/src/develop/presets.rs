//! Ready-made looks, all of Photogon's own, and the ones people save.

use super::knobs::{
    BLACKS, CLARITY, CONTRAST, DEHAZE, EXPOSURE, HIGHLIGHTS, SATURATION, SHADOWS, TEMPERATURE,
    TEXTURE, VIBRANCE, WHITES,
};
pub use super::looks::{remove, save, saved};
use super::settings::{Develop, GlowKind, Wheel};

pub struct Preset {
    pub group: &'static str,
    pub name: &'static str,
    knobs: &'static [(usize, f32)],
    more: fn(&mut Develop),
}

fn no(_: &mut Develop) {}

const fn preset(
    group: &'static str,
    name: &'static str,
    knobs: &'static [(usize, f32)],
    more: fn(&mut Develop),
) -> Preset {
    Preset {
        group,
        name,
        knobs,
        more,
    }
}

fn wheel(d: &mut Develop, i: usize, hue: f32, saturation: f32) {
    d.grading.wheels[i] = Wheel {
        hue,
        saturation,
        luminance: 0.0,
    };
}

pub static PRESETS: [Preset; 15] = [
    preset(
        "Color",
        "Warm evening",
        &[(TEMPERATURE, 28.0), (SHADOWS, 18.0), (VIBRANCE, 15.0)],
        |d| {
            wheel(d, 2, 70.0, 22.0);
        },
    ),
    preset(
        "Color",
        "Cool morning",
        &[(TEMPERATURE, -22.0), (HIGHLIGHTS, -25.0), (SHADOWS, 20.0)],
        |d| {
            wheel(d, 0, 250.0, 18.0);
        },
    ),
    preset(
        "Color",
        "Vivid",
        &[
            (CONTRAST, 18.0),
            (VIBRANCE, 40.0),
            (SATURATION, 6.0),
            (CLARITY, 14.0),
        ],
        no,
    ),
    preset(
        "Color",
        "Soft pastel",
        &[
            (EXPOSURE, 0.25),
            (CONTRAST, -25.0),
            (BLACKS, 25.0),
            (VIBRANCE, -12.0),
        ],
        no,
    ),
    preset(
        "Color",
        "Teal and amber",
        &[(CONTRAST, 12.0), (VIBRANCE, 10.0)],
        |d| {
            wheel(d, 0, 205.0, 34.0);
            wheel(d, 2, 65.0, 30.0);
        },
    ),
    preset(
        "Film",
        "Faded print",
        &[(CONTRAST, -12.0), (SATURATION, -18.0)],
        |d| {
            d.curve.points[0] = vec![(0, 26), (70, 74), (190, 194), (255, 242)];
            d.grain[0] = 18.0;
        },
    ),
    preset(
        "Film",
        "Grainy negative",
        &[(CONTRAST, 22.0), (SATURATION, -8.0)],
        |d| {
            d.grain = [48.0, 38.0, 60.0];
            d.vignette[0] = -14.0;
        },
    ),
    preset(
        "Film",
        "Red halos",
        &[(HIGHLIGHTS, -20.0), (CONTRAST, 8.0)],
        |d| {
            d.glow.kind = GlowKind::Halation;
            d.glow.amount = 45.0;
            d.glow.range = 65.0;
            d.grain[0] = 14.0;
        },
    ),
    preset("Black and White", "Plain gray", &[(SATURATION, -100.0)], no),
    preset(
        "Black and White",
        "Dark sky",
        &[(SATURATION, -100.0), (CONTRAST, 28.0), (CLARITY, 18.0)],
        |d| {
            d.mixer[5][2] = -60.0;
            d.mixer[4][2] = -35.0;
            d.mixer[1][2] = 12.0;
        },
    ),
    preset(
        "Black and White",
        "Soft silver",
        &[(SATURATION, -100.0), (CONTRAST, -10.0), (TEXTURE, -20.0)],
        |d| {
            d.glow.kind = GlowKind::Diffusion;
            d.glow.amount = 30.0;
            d.grain[0] = 12.0;
        },
    ),
    preset(
        "Light",
        "Open shadows",
        &[(SHADOWS, 45.0), (HIGHLIGHTS, -30.0), (BLACKS, 8.0)],
        no,
    ),
    preset(
        "Light",
        "Low key",
        &[(EXPOSURE, -0.6), (CONTRAST, 25.0), (SHADOWS, -20.0)],
        |d| {
            d.vignette[0] = -30.0;
        },
    ),
    preset(
        "Light",
        "High key",
        &[
            (EXPOSURE, 0.6),
            (WHITES, 20.0),
            (SHADOWS, 30.0),
            (CONTRAST, -15.0),
        ],
        no,
    ),
    preset(
        "Light",
        "Misty",
        &[(DEHAZE, -28.0), (CLARITY, -18.0), (CONTRAST, -8.0)],
        no,
    ),
];

/// The settings of a look over `d`: what is about this one picture (its cut,
/// shape, repairs, masks and white balance) stays.
pub fn over(look: &Develop, d: &Develop) -> Develop {
    Develop {
        kelvin: d.kelvin,
        crop: d.crop,
        geometry: d.geometry.clone(),
        optics: d.optics,
        repairs: d.repairs.clone(),
        masks: d.masks.clone(),
        ..look.clone()
    }
}

impl Preset {
    /// `start` is how the picture is with nothing done to it.
    pub fn apply(&self, d: &Develop, start: &Develop) -> Develop {
        let mut look = start.clone();
        self.knobs.iter().for_each(|(i, v)| look.knobs.0[*i] = *v);
        (self.more)(&mut look);
        over(&look, d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::develop::Crop;

    #[test]
    fn a_look_leaves_the_cut_alone_and_can_be_saved() {
        let start = Develop::raw();
        let d = Develop {
            crop: Some(Crop {
                edges: [0.1, 0.1, 0.9, 0.9],
                angle: 0.0,
            }),
            ..start.clone()
        };
        for p in &PRESETS {
            let made = p.apply(&d, &start);
            assert_eq!(made.crop, d.crop);
            assert_ne!(made, d, "{} does something", p.name);
        }
        let dir = std::env::temp_dir().join(format!("photogon-looks-{}", std::process::id()));
        let look = PRESETS[2].apply(&d, &start);
        save(&dir, "My look: 1/2", &look).unwrap();
        let all = saved(&dir);
        assert_eq!(all[0].0, "My look_ 1_2");
        assert_eq!(over(&all[0].1, &d), look);
        remove(&dir, "My look_ 1_2");
        assert!(saved(&dir).is_empty());
        std::fs::remove_dir(&dir).unwrap();
    }
}
