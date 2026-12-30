//! The pins of Blur Gallery: adding, choosing, moving and shaping them.

use egui::{Pos2, pos2};
use photogon_core::filter::fx::FxKind;
use photogon_core::filter::window::{Blurs, Field, Iris, Large, Spin, Tilt, Track};

use super::Work;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Field,
    Iris,
    Tilt,
    Path,
    Spin,
}

impl Kind {
    pub fn of(kind: FxKind) -> Self {
        match kind {
            FxKind::IrisBlur => Self::Iris,
            FxKind::TiltShiftBlur => Self::Tilt,
            FxKind::PathBlur => Self::Path,
            FxKind::SpinBlur => Self::Spin,
            _ => Self::Field,
        }
    }
}

/// One pin of a kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pin {
    pub kind: Kind,
    pub at: usize,
}

/// What of a pin is held.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Hold {
    Middle,
    /// The ring round it, which sets the blur.
    Ring,
    /// The ends of the two half axes, which also turn it.
    Axis(usize),
    /// Where the blur begins, from the middle to the outline.
    Inner,
    /// The two lines of a tilt.
    Band,
    Full,
    /// A point of a path.
    Point(usize),
}

#[derive(Default)]
pub struct State {
    /// What a click on the picture adds.
    pub kind: Kind,
    pub pick: Option<Pin>,
    pub(super) hold: Option<Hold>,
    /// What was held when the drag began.
    pub(super) from: Option<(Pos2, Blurs)>,
}

/// The ring round a pin, in points on the screen, and the blur all of it
/// stands for.
pub(super) const RING: f32 = 20.0;
pub(super) const RING_MOST: f32 = 100.0;

fn turned(at: (f32, f32), angle: f32, u: f32, v: f32) -> Pos2 {
    let (sin, cos) = angle.sin_cos();
    pos2(at.0 + u * cos - v * sin, at.1 + u * sin + v * cos)
}

/// The ends of the half axes, and a dot where the blur begins.
pub(super) fn axes(at: (f32, f32), r: (f32, f32), angle: f32, inner: f32) -> [Pos2; 5] {
    [
        turned(at, angle, r.0, 0.0),
        turned(at, angle, 0.0, r.1),
        turned(at, angle, -r.0, 0.0),
        turned(at, angle, 0.0, -r.1),
        turned(at, angle, r.0 * inner * 0.707, -r.1 * inner * 0.707),
    ]
}

/// A new pin in the middle of the picture, or at a place.
pub(super) fn added(b: &mut Blurs, kind: Kind, at: Pos2, size: (f32, f32)) -> Pin {
    let at = (at.x, at.y);
    let near = size.0.min(size.1);
    let n = match kind {
        Kind::Field => {
            b.used.field = true;
            b.fields.push(Field { at, blur: 15.0 });
            b.fields.len()
        }
        Kind::Iris => {
            b.used.iris = true;
            b.irises.push(Iris {
                at,
                radius: (near * 0.36, near * 0.36),
                angle: 0.0,
                square: 0.0,
                inner: 0.6,
                blur: 15.0,
            });
            b.irises.len()
        }
        Kind::Tilt => {
            b.used.tilt = true;
            b.tilts.push(Tilt {
                at,
                angle: 0.0,
                band: near * 0.12,
                full: near * 0.3,
                blur: 15.0,
            });
            b.tilts.len()
        }
        Kind::Path => {
            b.used.path = true;
            b.paths.push(Track {
                points: vec![(at.0 - near * 0.2, at.1), (at.0 + near * 0.2, at.1)],
                speed: (near * 0.05, near * 0.05),
                taper: 0.0,
                centered: true,
            });
            b.paths.len()
        }
        Kind::Spin => {
            b.used.spin = true;
            b.spins.push(Spin {
                at,
                radius: (near * 0.3, near * 0.3),
                angle: 0.0,
                inner: 0.6,
                turn: 15f32.to_radians(),
            });
            b.spins.len()
        }
    };
    Pin { kind, at: n - 1 }
}

/// What the window begins with.
pub(super) fn first(b: &mut Blurs, kind: Kind, size: (f32, f32)) -> Pin {
    added(b, kind, pos2(size.0 / 2.0, size.1 / 2.0), size)
}

/// Every pin that is switched on, with its middle.
pub(super) fn middles(b: &Blurs) -> Vec<(Pin, Pos2)> {
    let mut out = Vec::new();
    let mut add = |on: bool, kind: Kind, all: Vec<(f32, f32)>| {
        if on {
            let all = all.into_iter().enumerate();
            out.extend(all.map(|(at, p)| (Pin { kind, at }, pos2(p.0, p.1))));
        }
    };
    let u = b.used;
    add(
        u.field,
        Kind::Field,
        b.fields.iter().map(|f| f.at).collect(),
    );
    add(u.iris, Kind::Iris, b.irises.iter().map(|i| i.at).collect());
    add(u.tilt, Kind::Tilt, b.tilts.iter().map(|t| t.at).collect());
    add(u.spin, Kind::Spin, b.spins.iter().map(|s| s.at).collect());
    out
}

/// The blur of a pin that has a ring.
pub(super) fn blur_of(b: &mut Blurs, pin: Pin) -> Option<&mut f32> {
    match pin.kind {
        Kind::Field => b.fields.get_mut(pin.at).map(|f| &mut f.blur),
        Kind::Iris => b.irises.get_mut(pin.at).map(|i| &mut i.blur),
        Kind::Tilt => b.tilts.get_mut(pin.at).map(|t| &mut t.blur),
        Kind::Path | Kind::Spin => None,
    }
}

impl Work {
    pub(super) fn blurs(&mut self) -> Option<&mut Blurs> {
        match &mut self.large {
            Large::BlurGallery(b) => Some(b),
            _ => None,
        }
    }

    /// Takes the chosen pin, or the chosen light, away.
    pub(super) fn remove(&mut self) {
        self.note_step();
        if let Large::Lighting(l) = &mut self.large {
            if l.lights.len() > 1 && self.light.pick < l.lights.len() {
                l.lights.remove(self.light.pick);
                self.light.pick = 0;
                self.look.touch();
            }
            return;
        }
        let Some(pin) = self.blur.pick.take() else {
            return;
        };
        let Some(b) = self.blurs() else {
            return;
        };
        fn cut<T>(list: &mut Vec<T>, at: usize) {
            if at < list.len() {
                list.remove(at);
            }
        }
        match pin.kind {
            Kind::Field => cut(&mut b.fields, pin.at),
            Kind::Iris => cut(&mut b.irises, pin.at),
            Kind::Tilt => cut(&mut b.tilts, pin.at),
            Kind::Path => cut(&mut b.paths, pin.at),
            Kind::Spin => cut(&mut b.spins, pin.at),
        }
        self.look.touch();
    }
}
