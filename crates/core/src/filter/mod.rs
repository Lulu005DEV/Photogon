//! Image filters and the numeric kernels they share.

mod apply;
mod arrow;
mod bare;
pub mod blur;
mod blur4;
pub mod distance;
mod fourier;
pub mod fx;
pub mod liquify;
mod median;
mod median_wide;
mod noise;
mod reduced;
mod sharpen;
mod sheets;
mod stop;
mod stylize;
pub mod trap;
mod wide;
pub mod window;
mod work;

use serde::{Deserialize, Serialize};

use crate::geom::IRect;

pub use apply::{Plan, apply_planned, apply_to_layer, apply_within};
pub use reduced::apply_reduced;
pub use stop::{Watch, until, watched};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Filter {
    GaussianBlur {
        radius: f32,
    },
    BoxBlur {
        radius: u32,
    },
    /// Angle in degrees, anticlockwise from horizontal.
    MotionBlur {
        angle: f32,
        distance: u32,
    },
    Sharpen {
        amount: f32,
    },
    UnsharpMask {
        radius: f32,
        amount: f32,
        threshold: u8,
    },
    HighPass {
        radius: f32,
    },
    AddNoise {
        amount: f32,
        gaussian: bool,
        monochrome: bool,
    },
    Median {
        radius: u32,
    },
    Mosaic {
        cell: u32,
    },
    Emboss {
        angle: f32,
        height: f32,
        amount: f32,
    },
    FindEdges,
    Vignette {
        amount: f32,
    },
    /// A table-driven filter (see `fx`).
    Fx(fx::Fx),
}

/// Premultiplied pixels of a working rectangle.
#[derive(Clone)]
pub struct Image {
    pub rect: IRect,
    pub width: usize,
    pub height: usize,
    pub data: Vec<[f32; 4]>,
    /// Whether white is not the end: 32-bit pictures.
    pub open: bool,
}

impl Image {
    /// A premultiplied color number kept to what the picture can hold.
    pub(crate) fn kept(&self, v: f32, alpha: f32) -> f32 {
        if self.open {
            v.max(0.0)
        } else {
            v.clamp(0.0, alpha)
        }
    }

    /// The pixel at local coordinates, repeating the edges outwards.
    pub fn at(&self, x: isize, y: isize) -> [f32; 4] {
        let x = x.clamp(0, self.width as isize - 1) as usize;
        let y = y.clamp(0, self.height as isize - 1) as usize;
        self.data[y * self.width + x]
    }
}

impl Filter {
    /// The kind, when this is a table-driven filter.
    pub fn fx_kind(&self) -> Option<fx::FxKind> {
        match self {
            Self::Fx(fx) => Some(fx.kind),
            _ => None,
        }
    }

    /// Whether what it does to a pixel can depend on all of the picture.
    fn sees_all(self) -> bool {
        self.fx_kind().is_some_and(fx::FxKind::sees_all)
    }

    /// How far a pixel can spread or draw from its neighbours.
    fn reach(self) -> i32 {
        match self {
            Self::GaussianBlur { radius }
            | Self::UnsharpMask { radius, .. }
            | Self::HighPass { radius } => (radius * 3.0).ceil() as i32,
            Self::BoxBlur { radius } | Self::Median { radius } => radius as i32,
            Self::MotionBlur { distance, .. } => distance as i32 / 2 + 1,
            Self::Mosaic { cell } => cell as i32,
            Self::Sharpen { .. } | Self::FindEdges => 2,
            Self::Emboss { height, .. } => height.ceil() as i32,
            Self::AddNoise { .. } | Self::Vignette { .. } => 0,
            Self::Fx(fx) => fx.reach(),
        }
    }

    /// Whether the filter makes new pixels, so that it fills the canvas even
    /// on a layer that is empty.
    fn fills(self) -> bool {
        matches!(self, Self::Fx(fx) if fx.spec().fills)
    }

    /// Whether the filter can spread pixels into transparent surroundings.
    fn spreads(self) -> bool {
        match self {
            Self::Fx(fx) => fx.spec().spreads,
            _ => matches!(
                self,
                Self::GaussianBlur { .. }
                    | Self::BoxBlur { .. }
                    | Self::MotionBlur { .. }
                    | Self::Mosaic { .. }
            ),
        }
    }

    fn run(self, image: &Image, canvas: IRect, frame: IRect) -> Vec<[f32; 4]> {
        match self {
            Self::GaussianBlur { radius } => sharpen::gaussian(image, radius),
            Self::BoxBlur { radius } => sharpen::boxed(image, radius as usize),
            Self::MotionBlur { angle, distance } => stylize::motion(image, angle, distance),
            Self::Sharpen { amount } => sharpen::unsharp(image, 0.8, amount, 0),
            Self::UnsharpMask {
                radius,
                amount,
                threshold,
            } => sharpen::unsharp(image, radius, amount, threshold),
            Self::HighPass { radius } => sharpen::high_pass(image, radius),
            Self::AddNoise {
                amount,
                gaussian,
                monochrome,
            } => noise::add(image, amount, gaussian, monochrome),
            Self::Median { radius } => median::median(image, radius as isize),
            Self::Mosaic { cell } => stylize::mosaic(image, cell as i32),
            Self::Emboss {
                angle,
                height,
                amount,
            } => stylize::emboss(image, angle, height, amount),
            Self::FindEdges => stylize::edges(image),
            Self::Vignette { amount } => stylize::vignette(image, canvas, amount),
            Self::Fx(fx) => fx.run(image, &fx::Ctx { canvas, frame }),
        }
    }
}
