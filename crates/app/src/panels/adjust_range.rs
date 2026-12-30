//! Hue/Saturation for one colour range at a time, and Black & White with six
//! sliders and a tint.

use std::ops::RangeInclusive;

use egui::{Color32, Ui};
use photogon_core::adjust::auto_gray_mix;
use photogon_core::adjust::hue_limits::{self, Reach};
use photogon_core::adjust::hue_sat::Limits;
use photogon_core::adjust::on_image::between;
use photogon_core::color::{Rgba8, hsl_to_rgb};

use super::adjust::slider;
use super::adjust_session::{Pick, Session};
use super::adjust_tools::hand;
use super::{dots, hue_bar};

use crate::color_picker::solid_box;
use crate::icons;
use crate::widgets::Slider;

const RANGES: [&str; 7] = [
    "Master", "Reds", "Yellows", "Greens", "Cyans", "Blues", "Magentas",
];

/// The middle hue of each range, in degrees. All colors stand on red.
const HUES: [f32; 7] = [0.0, 0.0, 60.0, 120.0, 180.0, 240.0, 300.0];

const GRAY: Color32 = Color32::from_gray(128);

fn shade(hue: f32, saturation: f32, lightness: f32) -> Color32 {
    let (r, g, b) = hsl_to_rgb(hue.rem_euclid(360.0) / 360.0, saturation, lightness);
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgb(byte(r), byte(g), byte(b))
}

fn hues(from: f32, to: f32) -> Vec<Color32> {
    (0..=24)
        .map(|i| shade(from + (to - from) * i as f32 / 24.0, 1.0, 0.5))
        .collect()
}

fn tinted(ui: &mut Ui, name: &str, v: &mut i32, range: RangeInclusive<i32>, colors: &[Color32]) {
    ui.add(Slider::new(v, range).text(name).track(colors));
}

/// Black, the color and white.
fn lights(ui: &mut Ui, v: &mut i32, hue: f32, saturation: f32) {
    let middle = shade(hue, saturation, 0.5);
    let ends = [Color32::BLACK, middle, Color32::WHITE];
    tinted(ui, "Lightness", v, -100..=100, &ends);
}

/// Hue, Saturation and Lightness on rails that show what each one does to the
/// colors round `base`.
fn three(ui: &mut Ui, [hue, saturation, lightness]: [&mut i32; 3], base: f32) {
    let turned = hues(base - 180.0, base + 180.0);
    tinted(ui, "Hue", hue, -180..=180, &turned);
    let now = base + *hue as f32;
    let strong = [GRAY, shade(now, 0.5, 0.5), shade(now, 1.0, 0.5)];
    tinted(ui, "Saturation", saturation, -100..=100, &strong);
    lights(ui, lightness, now, 1.0);
}

type Ranges = Option<Box<[[i32; 3]; 6]>>;
type AllLimits = Option<Box<[Limits; 6]>>;

pub fn hue_saturation(
    ui: &mut Ui,
    values: [&mut i32; 3],
    colorize: &mut bool,
    (ranges, limits): (&mut Ranges, &mut AllLimits),
    s: &mut Session,
) {
    ui.horizontal(|ui| {
        let tip = "drag sideways on a color to change its saturation, with Ctrl its hue";
        hand(ui, tip, s);
        if *colorize {
            s.channel = 0;
        }
        ui.add_enabled_ui(!*colorize, |ui| {
            dots::row(ui, "Edit", &RANGES, 0, &mut s.channel);
        });
        if s.channel > 0 {
            range_droppers(ui, s);
        } else if matches!(s.pick, Some(Pick::Range(_))) {
            s.pick = None;
        }
    });
    let [hue, saturation, lightness] = values;
    let base = HUES[s.channel.min(6)];
    if s.channel == 0 {
        if *colorize {
            // Shown from 0, as a place on the color circle and an amount.
            let mut turn = hue.rem_euclid(360);
            let mut much = (*saturation + 100) / 2;
            tinted(ui, "Hue", &mut turn, 0..=360, &hues(0.0, 360.0));
            let pure = shade(turn as f32, 1.0, 0.5);
            tinted(ui, "Saturation", &mut much, 0..=100, &[GRAY, pure]);
            if turn != hue.rem_euclid(360) {
                *hue = if turn > 180 { turn - 360 } else { turn };
            }
            if much != (*saturation + 100) / 2 {
                *saturation = much * 2 - 100;
            }
            lights(ui, lightness, turn as f32, much as f32 / 100.0);
        } else {
            three(ui, [hue, saturation, lightness], base);
        }
    } else {
        let mut all = ranges.take().unwrap_or_default();
        let at = (s.channel - 1).min(5);
        let [h, sat, l] = &mut all[at];
        three(ui, [h, sat, l], base);
        // A range with nothing set is the same as no ranges at all.
        *ranges = (*all != [[0; 3]; 6]).then_some(all);
    }
    if ui.checkbox(colorize, "Colorize").changed() && *colorize {
        // As Photoshop starts it: the hue of red, a quarter saturated.
        (*hue, *saturation, *lightness) = (0, -50, 0);
    }
    if *colorize {
        return;
    }
    let after = [
        *hue as f32,
        *saturation as f32 / 100.0,
        *lightness as f32 / 100.0,
    ];
    if s.channel == 0 {
        hue_bar::show(ui, None, after);
        return;
    }
    let at = s.channel - 1;
    let now = hue_limits::of(limits, at);
    ui.weak(format!(
        "{}° / {}°    {}° \\ {}°",
        now[0], now[1], now[2], now[3]
    ))
    .on_hover_text("Where the range starts, is full, stops being full and ends");
    let mut new = now;
    hue_bar::show(ui, Some(&mut new), after);
    if new != now {
        hue_limits::set(limits, at, new);
    }
}

/// The three eyedroppers that set, widen and narrow a range.
fn range_droppers(ui: &mut Ui, s: &mut Session) {
    for (reach, sign, tip) in [
        (Reach::Set, "", "Pick the color range on the picture"),
        (Reach::Add, "+", "Add a color on the picture to the range"),
        (
            Reach::Subtract,
            "–",
            "Take a color on the picture out of the range",
        ),
    ] {
        let on = s.pick == Some(Pick::Range(reach));
        if icons::signed_dropper(ui, sign, tip, on).clicked() {
            s.pick = (!on).then_some(Pick::Range(reach));
        }
    }
}

/// The six sliders, in the order Photoshop shows them. Black & White from
/// 0.1.0 has three; the others then stand halfway between, which looks the
/// same, until one is moved.
pub fn black_white(
    ui: &mut Ui,
    weights: &mut [i32; 3],
    others: &mut Option<[i32; 3]>,
    tint: &mut Option<Rgba8>,
    s: &mut Session,
) {
    ui.horizontal(|ui| {
        hand(ui, "drag sideways on a color to change its slider", s);
        let mut on = tint.is_some();
        ui.checkbox(&mut on, "Tint");
        if let Some(t) = tint.as_mut() {
            solid_box(ui, "Tint color", t);
        }
        if on != tint.is_some() {
            *tint = on.then_some([225, 211, 179, 255]);
        }
        let tip = "Sets the mix so that the colors of this picture come out apart";
        if ui.button("Auto").on_hover_text(tip).clicked() {
            s.mix = true;
        }
    });
    if s.mix
        && let Some(p) = s.picture.take()
    {
        let [r, y, g, c, b, m] = auto_gray_mix(p.image.px.iter().copied());
        (*weights, *others, s.mix) = ([r, g, b], Some([y, c, m]), false);
    }
    let before = (*weights, others.unwrap_or_else(|| between(*weights)));
    let mut o = before.1;
    slider(ui, "Reds", &mut weights[0], -200, 300);
    slider(ui, "Yellows", &mut o[0], -200, 300);
    slider(ui, "Greens", &mut weights[1], -200, 300);
    slider(ui, "Cyans", &mut o[1], -200, 300);
    slider(ui, "Blues", &mut weights[2], -200, 300);
    slider(ui, "Magentas", &mut o[2], -200, 300);
    if (*weights, o) != before {
        *others = Some(o);
    }
}
