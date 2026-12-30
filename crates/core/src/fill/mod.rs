//! What can fill a shape: a colour, a gradient or a pattern. Used by fill
//! layers and by layer style overlays, strokes and glows.

mod gradient;
pub mod library;
mod mixing;
mod pattern;
pub mod pattern_files;
mod ramp;
mod spline;
pub mod swatches;
mod tiling;

pub use gradient::GradientFill;
pub use mixing::Method;
pub use pattern::{Builtin, MAX_PATTERN, Pattern, PatternFill, PatternRef};
pub use ramp::{Clear, ColorRamp, Noise, NoiseModel, Stop};

use serde::{Deserialize, Serialize};

use crate::color::{Rgba8, to_f32};
use crate::depth::Px;
use crate::geom::IRect;
use crate::space::{Own, Space};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Fill {
    Solid(Rgba8),
    Gradient(GradientFill),
    Pattern(PatternFill),
}

impl Fill {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Solid(_) => "Color",
            Self::Gradient(_) => "Gradient",
            Self::Pattern(_) => "Pattern",
        }
    }

    /// Rewrites the colours this fill holds, gradient stops included.
    pub fn recolor(&mut self, f: &impl Fn(Rgba8) -> Rgba8) {
        match self {
            Self::Solid(c) => *c = f(*c),
            Self::Gradient(g) => g.ramp.stops.iter_mut().for_each(|s| s.color = f(s.color)),
            Self::Pattern(_) => {}
        }
    }

    /// Straight-alpha pixels for canvas `rect`. Gradients and patterns are laid
    /// out against `bounds`, normally the layer's bounds.
    pub fn render(&self, library: &[Pattern], rect: IRect, bounds: IRect) -> Vec<Px> {
        match self {
            Self::Solid(c) => vec![to_f32(*c); rect.area()],
            Self::Gradient(g) => g.render(rect, bounds),
            Self::Pattern(p) => p.render(library, rect, bounds),
        }
    }

    /// A gradient of random colors.
    pub fn is_noise(&self) -> bool {
        matches!(self, Self::Gradient(g) if g.ramp.noise.is_some())
    }

    /// The same in a picture's own values.
    pub fn render_own<S: Space>(
        &self,
        own: &Own,
        library: &[Pattern],
        rect: IRect,
        bounds: IRect,
    ) -> Vec<S::Px> {
        match self {
            Self::Solid(c) => vec![S::own(own, vec![to_f32(*c)])[0]; rect.area()],
            Self::Gradient(g) => g.render_own::<S>(own, rect, bounds),
            Self::Pattern(p) => S::own(own, p.render(library, rect, bounds)),
        }
    }
}
