//! Color Balance. For each channel the nine sliders come down to where black
//! and white begin and one gamma, as PhotoCraft measured on Photoshop (see
//! `NOTICE.md`); the reference files agree within a step of 255.

use super::color::Function;

/// The curve of one channel.
struct Line {
    black: f32,
    white: f32,
    /// The power: one over the gamma.
    power: f32,
    start: Option<Start>,
}

/// A gamma above 1 would begin infinitely steep. Up to `end` the curve begins
/// with `slope` instead, and meets the power there at `height` with `tilt`.
#[derive(Clone, Copy)]
struct Start {
    end: f32,
    slope: f32,
    height: f32,
    tilt: f32,
}

impl Start {
    fn new(gamma: f32) -> Option<Self> {
        if gamma <= 1.0 {
            return None;
        }
        let (slope, power) = (2f32.powf(gamma), 1.0 / gamma);
        let end = (2.0 * slope.powf(1.0 / (power - 1.0))).min(1.0);
        (end > 0.0).then(|| Self {
            end,
            slope,
            height: end.powf(power),
            tilt: power * end.powf(power - 1.0),
        })
    }

    /// The cubic with those heights and slopes at its ends.
    fn at(self, v: f32) -> f32 {
        let t = v / self.end;
        let (t2, t3) = (t * t, t * t * t);
        let slopes = (t3 - 2.0 * t2 + t) * self.slope + (t3 - t2) * self.tilt;
        (slopes * self.end + (3.0 * t2 - 2.0 * t3) * self.height).clamp(0.0, 1.0)
    }
}

impl Line {
    fn new(tones: [[f32; 3]; 3], keep: bool, channel: usize) -> Self {
        let most = |t: [f32; 3]| t[0].max(t[1]).max(t[2]);
        let least = |t: [f32; 3]| t[0].min(t[1]).min(t[2]);
        let [shadows, middle, lights] = tones;
        let own = tones.map(|t| t[channel]);
        let (black, white, gamma) = if keep {
            // Only the differences between the channels count.
            let half = (most(middle) + least(middle)) / 2.0;
            (
                most(shadows) - own[0],
                own[2] - least(lights),
                own[1] - half,
            )
        } else {
            let gamma = own[1] + (own[0] + own[2]) / 2.0;
            ((-own[0]).max(0.0), own[2].max(0.0), gamma)
        };
        let gamma = 2f32.powf(gamma / 100.0);
        Self {
            black: black / 255.0,
            white: 1.0 - white / 255.0,
            power: 1.0 / gamma,
            start: Start::new(gamma),
        }
    }

    fn at(&self, v: f32) -> f32 {
        if v >= self.white {
            return 1.0;
        }
        if v <= self.black {
            return 0.0;
        }
        let v = (v - self.black) / (self.white - self.black);
        match self.start {
            Some(start) if v < start.end => start.at(v),
            _ => v.powf(self.power),
        }
    }
}

/// `tones` are the shadows, midtones and highlights, red to blue.
pub(super) fn balance(tones: [[i32; 3]; 3], keep: bool) -> Function {
    let tones = tones.map(|t| t.map(|v| (v as f32).clamp(-100.0, 100.0)));
    let lines = [0, 1, 2].map(|i| Line::new(tones, keep, i));
    Box::new(move |p| std::array::from_fn(|i| lines[i].at(p[i])))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sliders_move_what_they_say() {
        let still = balance([[0; 3]; 3], true)([0.2, 0.5, 0.9]);
        assert!(
            still
                .iter()
                .zip([0.2, 0.5, 0.9])
                .all(|(a, b)| (a - b).abs() < 1e-6)
        );
        // A gamma of 2 to the 1: twice the slope squared at black.
        let up = balance([[0; 3], [100, 0, 0], [0; 3]], false);
        let [r, g, b] = up([0.5, 0.5, 0.5]);
        assert!((r - 0.5f32.sqrt()).abs() < 1e-4 && g == 0.5 && b == 0.5);
        let start = up([0.001; 3])[0];
        assert!((start / 0.001 - 4.0).abs() < 0.1, "{start}");
        // Shadows to minus cut off that many steps of black.
        let cut = balance([[-50, 0, 0], [0; 3], [0; 3]], false);
        assert_eq!(cut([50.0 / 255.0; 3])[0], 0.0);
        // Keeping the luminosity, moving all three alike changes nothing.
        let same = balance([[30; 3], [40; 3], [-20; 3]], true)([0.3; 3]);
        assert!(same.iter().all(|v| (v - 0.3).abs() < 1e-5));
    }
}
