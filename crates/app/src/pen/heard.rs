//! Makes sense of what a pen says, whichever system it comes from.

use photogon_core::paint::Pen;

use crate::tools::stylus::Stylus;

/// A pen that leans this far, in radians, leans all the way: 60 degrees is
/// as far as most of them can tell.
const FLAT: f32 = std::f32::consts::FRAC_PI_3;

/// One thing a pen says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Word {
    /// It has come near the tablet, with its eraser end or not.
    Near { eraser: bool },
    /// It has gone away.
    Away,
    /// How it is held, where it can tell: 0 to 1, radians to the right and
    /// towards the hand, radians, and the wheel from 0 to 1.
    Held {
        pressure: Option<f32>,
        tilt: Option<[f32; 2]>,
        roll: Option<f32>,
        wheel: Option<f32>,
    },
}

#[derive(Default)]
pub struct Heard {
    near: Option<Stylus>,
}

fn sound(v: f32) -> Option<f32> {
    v.is_finite().then_some(v)
}

impl Heard {
    pub fn take(&mut self, word: Word) {
        match word {
            Word::Near { eraser } => {
                let pen = Pen::default();
                self.near = Some(Stylus { pen, eraser });
            }
            Word::Away => self.near = None,
            Word::Held {
                pressure,
                tilt,
                roll,
                wheel,
            } => {
                // Some drivers never say that it has come near.
                let stylus = self.near.get_or_insert_default();
                let pen = &mut stylus.pen;
                if let Some(p) = pressure.and_then(sound) {
                    pen.pressure = p.clamp(0.0, 1.0);
                }
                if let Some((x, y)) = tilt.and_then(|t| Some((sound(t[0])?, sound(t[1])?))) {
                    let lean = |v: f32| (v / FLAT).clamp(-1.0, 1.0);
                    let (x, y) = (lean(x), lean(y));
                    // Never further than flat, whichever way.
                    let far = x.hypot(y).max(1.0);
                    pen.tilt = Some((x / far, y / far));
                }
                if let Some(r) = roll.and_then(sound) {
                    pen.rotation = Some(r.to_degrees().rem_euclid(360.0));
                }
                if let Some(w) = wheel.and_then(sound) {
                    pen.wheel = Some(w.clamp(0.0, 1.0));
                }
            }
        }
    }

    /// The pen as it is now, while it is near.
    pub fn now(&self) -> Option<Stylus> {
        self.near
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTHING: Word = Word::Held {
        pressure: None,
        tilt: None,
        roll: None,
        wheel: None,
    };

    #[test]
    fn lean_turn_and_wheel_come_through_and_stay_until_told_otherwise() {
        let mut h = Heard::default();
        h.take(Word::Near { eraser: false });
        h.take(Word::Held {
            pressure: Some(0.4),
            tilt: Some([FLAT / 2.0, 0.0]),
            roll: Some(-std::f32::consts::FRAC_PI_2),
            wheel: Some(0.75),
        });
        h.take(NOTHING);
        let pen = h.now().unwrap_or_default().pen;
        assert_eq!((pen.pressure, pen.wheel), (0.4, Some(0.75)));
        assert_eq!(pen.tilt, Some((0.5, 0.0)));
        assert_eq!(pen.rotation, Some(270.0));
        h.take(Word::Away);
        assert_eq!(h.now(), None);
    }

    #[test]
    fn numbers_that_make_no_sense_are_not_taken() {
        let mut h = Heard::default();
        h.take(Word::Held {
            pressure: Some(f32::NAN),
            tilt: Some([9.0, 9.0]),
            roll: Some(f32::INFINITY),
            wheel: Some(-3.0),
        });
        let pen = h.now().unwrap_or_default().pen;
        assert_eq!(
            (pen.pressure, pen.wheel, pen.rotation),
            (1.0, Some(0.0), None)
        );
        let (x, y) = pen.tilt.unwrap_or_default();
        assert!((x.hypot(y) - 1.0).abs() < 1e-5);
    }

    #[test]
    fn the_eraser_end_is_known_as_such() {
        let mut h = Heard::default();
        h.take(Word::Near { eraser: true });
        assert!(h.now().is_some_and(|s| s.eraser));
        h.take(Word::Near { eraser: false });
        assert!(h.now().is_some_and(|s| !s.eraser));
    }
}
