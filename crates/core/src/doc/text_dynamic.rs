//! Dynamic Text: text on a line that sizes itself to fill it.

use kurbo::{Arc, BezPath, Circle, Point, Shape, Vec2};
use serde::{Deserialize, Serialize};

use super::{PathCmd, TextPath, TextSpec};
use crate::vector::commands_of;

/// The line a layer starts with. It can be reshaped afterwards.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DynamicShape {
    Circle,
    Arch,
    Bow,
}

impl DynamicShape {
    pub const ALL: [Self; 3] = [Self::Circle, Self::Arch, Self::Bow];

    pub fn label(self) -> &'static str {
        match self {
            Self::Circle => "Circle",
            Self::Arch => "Arch",
            Self::Bow => "Bow",
        }
    }

    /// The line for text that is `width` long, about the point `middle`.
    fn line(self, width: f64, middle: Point) -> Vec<PathCmd> {
        /// How much of a circle Arch and Bow are.
        const PART: f64 = std::f64::consts::PI * 0.75;
        let width = width.max(20.0);
        let path: BezPath = match self {
            Self::Circle => {
                // It starts at the bottom, so the text's middle is on top.
                let r = width / std::f64::consts::TAU;
                let around = Circle::new((0.0, 0.0), r).to_path(0.05);
                kurbo::Affine::translate(middle.to_vec2())
                    * kurbo::Affine::rotate(std::f64::consts::FRAC_PI_2)
                    * around
            }
            Self::Arch | Self::Bow => {
                let r = width / PART;
                // From the ends to the top or the bottom of the curve.
                let deep = r * (1.0 - (PART / 2.0).cos());
                let up = self == Self::Arch;
                let sign = if up { 1.0 } else { -1.0 };
                let center = middle + Vec2::new(0.0, sign * (r - deep / 2.0));
                let first = -sign * std::f64::consts::FRAC_PI_2 - sign * PART / 2.0;
                let arc = Arc::new(center, (r, r), first, sign * PART, 0.0);
                arc.to_path(0.05)
            }
        };
        commands_of(&path)
    }
}

/// Where the text is seen from the line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LineSide {
    #[default]
    Above,
    Center,
    Below,
}

impl LineSide {
    pub const ALL: [Self; 3] = [Self::Above, Self::Center, Self::Below];

    pub fn label(self) -> &'static str {
        match self {
            Self::Above => "Above",
            Self::Center => "Center",
            Self::Below => "Below",
        }
    }

    /// How far below the line the letters stand, in ems.
    pub fn drop(self) -> f32 {
        // The height of a capital letter is about 0.7 of the size.
        match self {
            Self::Above => 0.0,
            Self::Center => 0.35,
            Self::Below => 0.72,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dynamic {
    pub shape: DynamicShape,
    #[serde(default)]
    pub side: LineSide,
    /// Where the text starts and stops, as parts of the line. Round a closed
    /// line the end may be past 1.
    pub span: [f32; 2],
}

impl Dynamic {
    pub fn new(shape: DynamicShape) -> Self {
        Self {
            shape,
            side: LineSide::Above,
            span: [0.0, 1.0],
        }
    }
}

impl TextSpec {
    pub fn dynamic(&self) -> Option<Dynamic> {
        self.on_path.as_ref()?.dynamic
    }

    pub fn dynamic_mut(&mut self) -> Option<&mut Dynamic> {
        self.on_path.as_mut()?.dynamic.as_mut()
    }

    /// The size follows from the line or the box and cannot be set.
    pub fn sizes_itself(&self) -> bool {
        self.dynamic().is_some() || self.fits_box()
    }

    /// A paragraph box whose text is as large as fits.
    pub fn fits_box(&self) -> bool {
        self.fit_box && self.text_box().is_some()
    }

    /// Puts the text on a line of this shape. `width` is how long it is now
    /// and `middle` where its middle is, both in text space.
    pub fn make_dynamic(&mut self, shape: DynamicShape, width: f32, middle: (f32, f32)) {
        let middle = Point::new(f64::from(middle.0), f64::from(middle.1));
        let old = self.on_path.take().and_then(|p| Some((p.flip, p.dynamic?)));
        let mut dynamic = Dynamic::new(shape);
        let flip = old.map(|(flip, d)| {
            dynamic.side = d.side;
            flip
        });
        self.on_path = Some(TextPath {
            commands: shape.line(f64::from(width), middle),
            start: 0.0,
            flip: flip.unwrap_or(false),
            dynamic: Some(dynamic),
        });
        self.drop_box();
        self.warp = None;
    }

    /// Makes every size in the text `by` times as large.
    pub fn scale_sizes(&mut self, by: f32) {
        self.size = (self.size * by).clamp(0.5, 5000.0);
        for run in &mut self.runs {
            let style = &mut run.style;
            for v in [&mut style.size, &mut style.leading, &mut style.baseline]
                .into_iter()
                .flatten()
            {
                *v *= by;
            }
        }
    }
}
