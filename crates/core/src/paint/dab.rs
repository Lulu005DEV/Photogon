//! One dab: where it lands and how big, turned, round, strong and coloured
//! it is, worked out from the brush settings and the pen.

use std::f32::consts::TAU;

use super::BrushSettings;
use super::parts::{Control, Driven, Turning};
use super::pen::Pen;
use super::pose::Pose;
use super::rng::Rng;
use crate::color::Rgba8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dab {
    pub x: f32,
    pub y: f32,
    pub size: f32,
    /// Radians.
    pub angle: f32,
    pub roundness: f32,
    pub flow: f32,
    /// The most this dab can cover, 0 to 1.
    pub opacity: f32,
    /// Mirrored left to right, and top to bottom.
    pub flip: (bool, bool),
    /// Set only when the colour varies from dab to dab.
    pub colour: Option<[u8; 3]>,
    /// The way the stroke goes, once there is one.
    pub direction: Option<f32>,
    pub pen: Pen,
    /// How deep the texture is in it, where every dab has its own.
    pub depth: f32,
}

impl Default for Dab {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            size: 1.0,
            angle: 0.0,
            roundness: 1.0,
            flow: 1.0,
            opacity: 1.0,
            flip: (false, false),
            colour: None,
            direction: None,
            pen: Pen::default(),
            depth: 1.0,
        }
    }
}

/// Hands out dabs along a stroke, one at a time.
pub struct Dabber {
    pub(super) brush: BrushSettings,
    pub(super) rng: Rng,
    pub(super) count: u32,
    /// How the stroke began: its direction and the turn of the pen.
    pub(super) began: Option<(f32, f32)>,
    /// The one color of a stroke that has only one.
    pub(super) tint: Option<[u8; 3]>,
}

impl Dabber {
    pub fn new(brush: BrushSettings) -> Self {
        Self {
            brush,
            rng: Rng::new(brush.seed),
            count: 0,
            began: None,
            tint: None,
        }
    }

    pub fn random(&mut self) -> &mut Rng {
        &mut self.rng
    }

    /// How much is left of a fading out, 1 to 0.
    fn fade(&self) -> f32 {
        1.0 - (self.count as f32 / self.brush.dynamics.fade_steps.max(1.0)).min(1.0)
    }

    /// What a control makes of the pen now.
    pub fn drive(&self, pen: &Pen, control: Control, least: f32) -> f32 {
        pen.drive(control, least, self.fade())
    }

    /// The same with its jitter.
    pub fn driven(&mut self, pen: &Pen, by: Driven) -> f32 {
        let v = self.drive(pen, by.control, by.least);
        if by.jitter > 0.0 {
            v * (1.0 - by.jitter * self.rng.unit())
        } else {
            v
        }
    }

    /// What the dynamics turn the tip by, in radians.
    fn turned(&self, direction: f32, pen: &Pen) -> f32 {
        let (first, turn) = self.began.unwrap_or((direction, 0.0));
        match self.brush.dynamics.turning() {
            Turning::Off => 0.0,
            Turning::Fade => TAU * (1.0 - self.fade()),
            Turning::Pressure => TAU * pen.pressure,
            Turning::Tilt => pen.towards().unwrap_or(0.0),
            Turning::Wheel => TAU * pen.wheel.unwrap_or(0.0),
            Turning::InitialDirection => first,
            Turning::Direction => direction,
            Turning::InitialRotation => turn,
            Turning::Rotation => pen.rotation.unwrap_or(0.0).to_radians(),
        }
    }

    /// The next dab at `at`. `direction` is the way the stroke is heading, in
    /// radians.
    pub fn next(
        &mut self,
        at: (f32, f32),
        direction: f32,
        pen: Pen,
        (fg, bg): (Rgba8, Rgba8),
    ) -> Dab {
        let (b, d) = (self.brush, self.brush.dynamics);
        let turn = pen.rotation.unwrap_or(0.0).to_radians();
        self.began.get_or_insert((direction, turn));
        let fade = self.fade();
        let drive = |control: Control, floor: f32| pen.drive(control, floor, fade);
        let forced = |on: bool, control: Control| if on { Control::Pressure } else { control };
        let by_size = forced(b.pressure_size, d.size);
        let mut size =
            b.size * drive(by_size, d.size_min) * (1.0 - d.size_jitter * self.rng.unit());
        if by_size == Control::Tilt {
            size *= 1.0 + (d.tilt_scale - 1.0) * pen.lean().unwrap_or(0.0);
            size = size.max(b.size * d.size_min);
        }
        let flow = b.flow * drive(d.flow, d.flow_min) * (1.0 - d.flow_jitter * self.rng.unit());
        let (turn, lean) = if b.pose.enabled || d.projection {
            Pose::lean(&pen)
        } else {
            (0.0, 1.0)
        };
        let mut angle =
            b.angle.to_radians() + turn + d.angle_jitter * std::f32::consts::PI * self.rng.signed();
        angle += self.turned(direction, &pen);
        let squash = (1.0 - d.roundness_jitter * self.rng.unit() * (1.0 - d.roundness_min))
            * drive(d.roundness, d.roundness_min);
        let colour = b.colour.is_active().then(|| match self.tint {
            Some(kept) if b.colour.per_stroke => kept,
            _ => self.colour(fg, bg, 1.0 - drive(b.colour.control, 0.0)),
        });
        self.tint = colour;
        let mut opacity = drive(forced(b.pressure_opacity, d.opacity), d.opacity_min);
        // Only what is switched on takes a random number, so older strokes
        // keep the jitter they had.
        if d.opacity_jitter > 0.0 {
            opacity *= 1.0 - d.opacity_jitter * self.rng.unit();
        }
        let mut turned = |on: bool| on && self.rng.unit() < 0.5;
        let flip = (turned(d.flip_x) != b.flip_x, turned(d.flip_y) != b.flip_y);
        let t = b.texture;
        let mut depth = t.depth;
        if t.enabled && t.each_tip {
            depth *= drive(t.depth_control, t.depth_min);
            if t.depth_jitter > 0.0 {
                depth *= 1.0 - t.depth_jitter * self.rng.unit();
            }
        }
        self.count += 1;
        Dab {
            x: at.0,
            y: at.1,
            size: size.max(0.5),
            angle,
            roundness: (b.roundness * squash * lean).clamp(0.05, 1.0),
            flow: flow.clamp(0.0, 1.0),
            opacity: opacity.clamp(0.0, 1.0),
            flip,
            colour,
            direction: None,
            pen,
            depth,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dab(size: f32) -> Dab {
        Dab {
            x: 10.0,
            y: 10.0,
            size,
            ..Dab::default()
        }
    }

    #[test]
    fn a_squashed_tip_is_shorter_than_it_is_wide() {
        let b = BrushSettings {
            hardness: 1.0,
            ..BrushSettings::default()
        };
        let mut d = dab(20.0);
        d.roundness = 0.5;
        let none = crate::paint::BrushImages::default();
        assert!(b.tip_at(&none, &d, 18.0, 10.0) > 0.9);
        assert!(b.tip_at(&none, &d, 10.0, 17.0) < 0.1);
        d.angle = std::f32::consts::FRAC_PI_2;
        assert!(b.tip_at(&none, &d, 10.0, 17.0) > 0.9);
    }

    #[test]
    fn pressure_scales_size() {
        let mut brush = BrushSettings::default();
        brush.dynamics.size = Control::Pressure;
        brush.dynamics.size_min = 0.25;
        let mut dabber = Dabber::new(brush);
        let c = ([0; 4], [0; 4]);
        let full = dabber.next((0.0, 0.0), 0.0, Pen::pressed(1.0), c).size;
        let light = dabber.next((0.0, 0.0), 0.0, Pen::pressed(0.0), c).size;
        assert_eq!(full, 24.0);
        assert_eq!(light, 6.0);
    }

    #[test]
    fn pencil_snaps_to_whole_pixels() {
        let p = BrushSettings::pencil();
        assert_eq!(p.snap(1.0, (3.7, 4.2)), (3.5, 4.5));
        assert_eq!(p.snap(2.0, (3.7, 4.2)), (4.0, 4.0));
    }
}
