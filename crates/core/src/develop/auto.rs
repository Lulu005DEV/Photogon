//! Settings the picture itself asks for: a white balance that makes a place
//! gray, and light that uses the whole range.

use std::sync::Arc;

use super::knobs::{
    BLACKS, CONTRAST, EXPOSURE, HIGHLIGHTS, SHADOWS, TEMPERATURE, TINT, VIBRANCE, WHITES,
};
use super::masks::Place;
use super::plan::{Plan, Repaired, white_of};
use super::settings::Develop;
use super::source::Source;
use super::space::{TO_SRGB, times};

/// How far from gray a color is.
fn off(c: [f32; 3]) -> f32 {
    let c = times(&TO_SRGB, c);
    let most = c.iter().copied().fold(1e-6, f32::max);
    let gray = c.iter().sum::<f32>() / 3.0;
    c.iter().map(|v| ((v - gray) / most).powi(2)).sum()
}

/// `d` with the white balance that makes the colors round `place` gray.
pub fn balanced(source: &Source, d: &Develop, place: Place) -> Develop {
    let (w, h) = source.size();
    let (x, y) = ((place[0] * w as f32) as i64, (place[1] * h as f32) as i64);
    let near = (w.max(h) / 1500).max(1) as i64;
    let mut c = [0.0; 3];
    for j in -near..=near {
        for i in -near..=near {
            let p = source.levels[0].get(x + i, y + j);
            (0..3).for_each(|k| c[k] += p[k]);
        }
    }
    if c.iter().all(|v| *v <= 1e-5) {
        return d.clone();
    }
    // Both settings on a scale where a step looks about as big anywhere.
    let raw = source.as_shot.is_some();
    let with = |v: [f32; 2]| {
        let mut out = d.clone();
        if raw {
            out.kelvin = Some([1e6 / v[0].clamp(20.0, 500.0), v[1].clamp(-150.0, 150.0)]);
        } else {
            out.kelvin = None;
            out.knobs.0[TEMPERATURE] = v[0].clamp(-100.0, 100.0);
            out.knobs.0[TINT] = v[1].clamp(-100.0, 100.0);
        }
        out
    };
    let cost = |v: [f32; 2]| off(times(&white_of(source, &with(v)), c));
    let mut best = source.as_shot.map_or([0.0; 2], |s| [1e6 / s[0], s[1]]);
    let (mut low, mut step) = (cost(best), 40.0f32);
    while step > 0.05 {
        let ways = [[step, 0.0], [-step, 0.0], [0.0, step], [0.0, -step]];
        let next = ways
            .iter()
            .map(|s| [best[0] + s[0], best[1] + s[1]])
            .map(|v| (cost(v), v))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        match next {
            Some((c, v)) if c < low => (low, best) = (c, v),
            _ => step *= 0.5,
        }
    }
    let mut out = with(best);
    if let Some(k) = &mut out.kelvin {
        *k = [(k[0] / 10.0).round() * 10.0, k[1].round()];
    }
    for i in [TEMPERATURE, TINT] {
        out.knobs.0[i] = out.knobs.0[i].round();
    }
    out
}

/// `d` with the sliders of Light set so that the middle is neither dark nor
/// pale and the ends are reached.
pub fn auto(source: &Arc<Source>, d: &Develop) -> Develop {
    let mut out = d.clone();
    for i in EXPOSURE..=BLACKS {
        out.knobs.0[i] = 0.0;
    }
    out.masks.clear();
    let mut kept = Repaired::default();
    let mut levels = |d: &Develop| {
        let small = Plan::new(source, d, &mut kept).small;
        let shown = |p: &[f32; 4]| 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2];
        let mut y: Vec<f32> = small.px.iter().map(shown).collect();
        y.sort_by(f32::total_cmp);
        [0.005, 0.1, 0.5, 0.9, 0.995].map(|q| y[((y.len() - 1) as f32 * q) as usize])
    };
    let mut l = levels(&out);
    for _ in 0..4 {
        // Half way to a middle gray: a night stays a night.
        let want = 0.5 * l[2] + 0.5 * 0.47;
        let by = ((want.max(0.02) / l[2].max(0.02)).log2() * 1.4).clamp(-1.0, 1.0);
        let next = (out.knobs.0[EXPOSURE] + by * 0.5).clamp(-2.0, 2.5);
        out.knobs.0[EXPOSURE] = (next * 20.0).round() / 20.0;
        l = levels(&out);
    }
    let whole = |v: f32| v.round().clamp(-100.0, 100.0);
    out.knobs.0[HIGHLIGHTS] = whole((0.80 - l[3]).min(0.0) * 220.0);
    out.knobs.0[SHADOWS] = whole((0.20 - l[1]).max(0.0) * 220.0);
    let spread = l[3] - l[1];
    out.knobs.0[CONTRAST] = whole(((0.55 - spread) * 60.0).clamp(-15.0, 30.0));
    let l = levels(&out);
    out.knobs.0[WHITES] = whole(((0.98 - l[4]) * 120.0).clamp(-40.0, 50.0));
    out.knobs.0[BLACKS] = whole(((0.02 - l[0]) * 180.0).clamp(-50.0, 40.0));
    out.knobs.0[VIBRANCE] = 15.0;
    out.masks.clone_from(&d.masks);
    out
}
