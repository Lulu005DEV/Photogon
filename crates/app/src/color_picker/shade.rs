//! The colour in the Color Picker, kept in every space at once, so a grey
//! remembers its hue and typing in one field does not disturb the others.

use photogon_core::Rgba8;
use photogon_core::color_spaces::{hsb_to_rgb, lab_to_rgb, rgb_to_hsb, rgb_to_lab, web_safe};

/// The component the vertical slider controls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Axis {
    #[default]
    Hue,
    Saturation,
    Brightness,
    Red,
    Green,
    Blue,
    Light,
    LabA,
    LabB,
}

impl Axis {
    /// The largest and smallest value each component takes.
    pub fn range(self) -> (f32, f32) {
        match self {
            Self::Hue => (0.0, 360.0),
            Self::Saturation | Self::Brightness | Self::Light => (0.0, 100.0),
            Self::Red | Self::Green | Self::Blue => (0.0, 255.0),
            Self::LabA | Self::LabB => (-128.0, 127.0),
        }
    }

    /// The components the colour field shows across and up.
    pub fn field(self) -> (Self, Self) {
        match self {
            Self::Hue => (Self::Saturation, Self::Brightness),
            Self::Saturation => (Self::Hue, Self::Brightness),
            Self::Brightness => (Self::Hue, Self::Saturation),
            Self::Red => (Self::Blue, Self::Green),
            Self::Green => (Self::Blue, Self::Red),
            Self::Blue => (Self::Red, Self::Green),
            Self::Light => (Self::LabA, Self::LabB),
            Self::LabA => (Self::LabB, Self::Light),
            Self::LabB => (Self::LabA, Self::Light),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shade {
    rgb: [f32; 3],
    hsb: [f32; 3],
    lab: [f32; 3],
    pub alpha: u8,
}

impl Shade {
    pub fn new(c: Rgba8) -> Self {
        Self {
            rgb: [0, 1, 2].map(|i| f32::from(c[i])),
            hsb: rgb_to_hsb(c),
            lab: rgb_to_lab(c),
            alpha: c[3],
        }
    }

    pub fn color(&self) -> Rgba8 {
        let [r, g, b] = self.rgb.map(|v| v.round().clamp(0.0, 255.0) as u8);
        [r, g, b, self.alpha]
    }

    /// Another colour, keeping the opacity, and the hue where the new colour
    /// has none of its own.
    pub fn set(&mut self, c: Rgba8) {
        if c[..3] == self.color()[..3] {
            return;
        }
        let was = self.hsb;
        *self = Self {
            alpha: self.alpha,
            ..Self::new(c)
        };
        if self.hsb[1] <= 0.0 {
            self.hsb[0] = was[0];
        }
        if self.hsb[2] <= 0.0 {
            self.hsb[1] = was[1];
        }
    }

    pub fn get(&self, axis: Axis) -> f32 {
        match axis {
            Axis::Hue => self.hsb[0],
            Axis::Saturation => self.hsb[1],
            Axis::Brightness => self.hsb[2],
            Axis::Red => self.rgb[0],
            Axis::Green => self.rgb[1],
            Axis::Blue => self.rgb[2],
            Axis::Light => self.lab[0],
            Axis::LabA => self.lab[1],
            Axis::LabB => self.lab[2],
        }
    }

    pub fn put(&mut self, axis: Axis, value: f32) {
        let (low, high) = axis.range();
        let value = value.clamp(low, high);
        let slot = match axis {
            Axis::Hue | Axis::Saturation | Axis::Brightness => &mut self.hsb,
            Axis::Red | Axis::Green | Axis::Blue => &mut self.rgb,
            Axis::Light | Axis::LabA | Axis::LabB => &mut self.lab,
        };
        slot[(axis as usize) % 3] = value;
        match axis {
            Axis::Hue | Axis::Saturation | Axis::Brightness => {
                let kept = self.hsb;
                self.take(hsb_to_rgb(kept));
                self.hsb = kept;
            }
            Axis::Red | Axis::Green | Axis::Blue => {
                let c = self.color();
                let was = self.hsb;
                self.take(c);
                if self.hsb[1] <= 0.0 {
                    self.hsb[0] = was[0];
                }
            }
            Axis::Light | Axis::LabA | Axis::LabB => {
                let kept = self.lab;
                self.take(lab_to_rgb(kept).0);
                self.lab = kept;
            }
        }
    }

    fn take(&mut self, c: Rgba8) {
        *self = Self {
            alpha: self.alpha,
            ..Self::new(c)
        };
    }

    /// Moves to the nearest web colour.
    pub fn snap_to_web(&mut self) {
        self.set(web_safe(self.color()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_grey_remembers_its_hue_and_black_its_saturation() {
        let mut s = Shade::new([40, 90, 200, 255]);
        let hue = s.get(Axis::Hue);
        s.put(Axis::Saturation, 0.0);
        assert_eq!(s.get(Axis::Hue), hue);
        s.put(Axis::Saturation, 80.0);
        assert!(s.color()[2] > s.color()[0], "still blue: {:?}", s.color());
        s.put(Axis::Brightness, 0.0);
        s.put(Axis::Brightness, 70.0);
        assert!((s.get(Axis::Saturation) - 80.0).abs() < 0.01);
    }

    #[test]
    fn every_component_can_be_set_and_read_back() {
        for (axis, v) in [
            (Axis::Hue, 200.0),
            (Axis::Saturation, 40.0),
            (Axis::Brightness, 60.0),
            (Axis::Red, 12.0),
            (Axis::Green, 34.0),
            (Axis::Blue, 56.0),
            (Axis::Light, 55.0),
            (Axis::LabA, 20.0),
            (Axis::LabB, -30.0),
        ] {
            let mut s = Shade::new([100, 150, 90, 77]);
            s.put(axis, v);
            assert_eq!(s.get(axis), v, "{axis:?}");
            assert_eq!(s.color()[3], 77, "opacity is left alone");
        }
        let mut s = Shade::new([0, 0, 0, 255]);
        s.put(Axis::Red, 900.0);
        assert_eq!(s.color(), [255, 0, 0, 255]);
    }

    #[test]
    fn the_field_never_repeats_the_slider() {
        for a in [Axis::Hue, Axis::Red, Axis::Blue, Axis::Light, Axis::LabB] {
            let (x, y) = a.field();
            assert!(x != a && y != a && x != y);
        }
    }
}
