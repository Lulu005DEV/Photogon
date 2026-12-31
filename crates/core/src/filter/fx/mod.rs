//! Table-driven filters: a kind and a short list of numbers. See `spec.rs`.

mod alike;
mod artistic;
mod artistic_more;
mod artistic_paint;
mod blocks;
mod blurs;
mod brush_sprays;
mod brush_strokes;
mod camera;
mod camera_mix;
mod cells;
mod cutout;
mod dehaze;
mod distort;
mod edge_blurs;
mod flare;
mod gallery;
mod gallery_guides;
mod gallery_pins;
mod gallery_specs;
mod generate;
mod group;
mod halftone;
mod hdr_tone;
mod kinds;
mod lens;
mod lighting;
mod morph;
mod noisefn;
mod paper;
mod pixel2;
mod place;
pub(super) mod quick;
mod render;
mod restore;
mod shadows;
mod shadows_math;
mod shake;
mod shake_find;
#[cfg(test)]
mod shake_tests;
mod shape_blur;
mod shapes;
mod sketch;
mod sketch_lines;
mod sketch_more;
mod spec;
mod stored;
mod stylise;
mod surface;
mod table;
mod texture;
mod tiled;
mod tone;
mod tree;
pub(crate) mod util;
mod waves;
mod wind;

use serde::{Deserialize, Serialize};

pub(crate) use camera_mix::dehaze as lift_haze;
pub use gallery_guides::guides;
pub use gallery_pins::{Handle, drag as drag_handle, handles};
pub use group::Group;
pub use kinds::FxKind;
pub use spec::{Ctl, Param, Reach, Spec};
pub(crate) use tone::film_grain;

use super::Image;
use crate::geom::IRect;

pub const MAX_PARAMS: usize = 48;

pub type Values = [f32; MAX_PARAMS];

/// Where the filter works: the picture's canvas, and the frame the effect is
/// laid out in (the selection's bounds, or the canvas), which is what centres
/// and wraps refer to.
pub struct Ctx {
    pub canvas: IRect,
    pub frame: IRect,
}

/// A filter and its settings.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fx {
    pub kind: FxKind,
    #[serde(with = "stored")]
    pub values: Values,
}

use table::{RUNNERS, SPECS};

static MISSING: Spec = Spec::new("(missing)", Group::Other, &[]);

/// Menu labels are built once, so they can be handed out as `&'static str`.
fn labels() -> &'static [&'static str] {
    static LABELS: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    LABELS.get_or_init(|| {
        let leaked = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
        FxKind::ALL
            .iter()
            .map(|k| leaked(k.spec().label()))
            .collect()
    })
}

impl FxKind {
    /// The menu label, such as "Lens Blur…".
    pub fn label(self) -> &'static str {
        let at = Self::ALL.iter().position(|&k| k == self);
        at.and_then(|i| labels().get(i).copied()).unwrap_or("")
    }

    /// Whether a pixel's new value can depend on the whole picture, however
    /// near its own surroundings the filter looks otherwise.
    pub fn sees_all(self) -> bool {
        matches!(self, Self::Average | Self::ShadowsHighlights)
    }

    pub fn spec(self) -> &'static Spec {
        SPECS.iter().find_map(|f| f(self)).unwrap_or(&MISSING)
    }

    /// Every kind in a menu group, in table order.
    pub fn in_group(group: Group) -> impl Iterator<Item = Self> {
        Self::ALL
            .iter()
            .copied()
            .filter(move |k| k.spec().group == group)
    }
}

impl Fx {
    /// The kind with its default settings.
    pub fn new(kind: FxKind) -> Self {
        let mut values = [0.0; MAX_PARAMS];
        for (v, p) in values.iter_mut().zip(kind.spec().params) {
            *v = p.default;
        }
        Self { kind, values }
    }

    pub fn spec(&self) -> &'static Spec {
        self.kind.spec()
    }

    /// The settings forced into the ranges the table allows.
    pub fn clamped(mut self) -> Self {
        for (v, p) in self.values.iter_mut().zip(self.kind.spec().params) {
            *v = p.clamp(*v);
        }
        self
    }

    pub fn reach(&self) -> i32 {
        match self.spec().reach {
            Reach::Own => 0,
            Reach::Fixed(n) => n,
            Reach::Setting(i, scale) => (self.values[i] * scale).ceil() as i32,
            Reach::Larger(i, j, scale) => {
                (self.values[i].max(self.values[j]) * scale).ceil() as i32
            }
            Reach::Whole => 100_000,
        }
    }

    /// Name and first setting, for lists of smart filters.
    pub fn describe(&self) -> String {
        let spec = self.spec();
        match spec.params.first() {
            Some(p) if !matches!(p.ctl, Ctl::Choice(_) | Ctl::Seed | Ctl::Check | Ctl::Rgb(_)) => {
                format!("{} ({} {})", spec.name, p.label, self.values[0])
            }
            _ => spec.name.to_owned(),
        }
    }

    pub(crate) fn run(&self, image: &Image, ctx: &Ctx) -> Vec<[f32; 4]> {
        let fx = self.clamped();
        let v = &fx.values;
        RUNNERS
            .iter()
            .find_map(|f| f(fx.kind, image, ctx, v))
            .unwrap_or_else(|| image.data.clone())
    }
}
