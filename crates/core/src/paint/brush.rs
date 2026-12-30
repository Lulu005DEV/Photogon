//! Brush settings and the round tip.

use serde::{Deserialize, Serialize};

use super::parts::{ColourDynamics, Dual, Dynamics, Scatter, Symmetry, Texture, TipKind};
use super::pose::Pose;
use super::smooth::Smooth;
use super::tips::{Airbrush, Bristle, Erodible};
use crate::blend::BlendMode;
use crate::geom::IRect;

/// Where paint goes. Layers have no such modes, only tools that paint.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Place {
    /// On what is there, mixed the way the blend mode says.
    #[default]
    Over,
    /// Under what is there: it shows through clear and half-clear parts.
    Behind,
    /// Takes away instead of painting.
    Clear,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BrushSettings {
    /// Diameter in pixels.
    pub size: f32,
    /// 0 is fully soft, 1 has a crisp anti-aliased edge.
    pub hardness: f32,
    /// Ceiling for a whole stroke.
    pub opacity: f32,
    /// How much each dab adds towards that ceiling.
    pub flow: f32,
    /// Distance between dabs as a fraction of the size.
    pub spacing: f32,
    /// Degrees the tip is turned.
    pub angle: f32,
    /// Height of the tip against its width, 0.05 to 1.
    pub roundness: f32,
    /// Mirrors the tip left to right.
    pub flip_x: bool,
    /// Mirrors the tip top to bottom.
    pub flip_y: bool,
    pub tip: TipKind,
    pub bristle: Bristle,
    pub erodible: Erodible,
    pub airbrush: Airbrush,
    /// Hard edges with no anti-aliasing (the Pencil).
    pub aliased: bool,
    /// How paint mixes with what is under it.
    pub blend: BlendMode,
    /// Behind or Clear, which only brushes have, in place of `blend`.
    pub place: Place,
    /// Lag that evens out a shaky hand, 0 to 1.
    pub smoothing: f32,
    pub smooth: Smooth,
    /// Paint keeps building up while the pointer is held still.
    pub build_up: bool,
    pub scatter: Scatter,
    pub texture: Texture,
    pub dual: Dual,
    pub dynamics: Dynamics,
    pub colour: ColourDynamics,
    pub pose: Pose,
    /// Grain in the soft parts of the tip.
    pub noise: bool,
    /// Paint gathers at the edges of the stroke, like watercolour.
    pub wet_edges: bool,
    /// Choosing another textured brush keeps this texture and its scale.
    pub protect_texture: bool,
    /// The pen's pressure sets the size, whatever the dynamics say.
    pub pressure_size: bool,
    /// The pen's pressure sets the opacity, whatever the dynamics say.
    pub pressure_opacity: bool,
    pub symmetry: Symmetry,
    /// Where the mirror lines cross; the middle of the canvas when `None`.
    pub symmetry_centre: Option<(f32, f32)>,
    /// Seeds the random jitter, so a stroke can be repeated exactly.
    pub seed: u32,
}

impl Default for BrushSettings {
    fn default() -> Self {
        Self {
            size: 24.0,
            hardness: 0.8,
            opacity: 1.0,
            flow: 1.0,
            spacing: 0.1,
            angle: 0.0,
            roundness: 1.0,
            flip_x: false,
            flip_y: false,
            tip: TipKind::Round,
            bristle: Bristle::default(),
            erodible: Erodible::default(),
            airbrush: Airbrush::default(),
            aliased: false,
            blend: BlendMode::Normal,
            place: Place::Over,
            smoothing: 0.0,
            smooth: Smooth::default(),
            build_up: false,
            scatter: Scatter::default(),
            texture: Texture::default(),
            dual: Dual::default(),
            dynamics: Dynamics::default(),
            colour: ColourDynamics::default(),
            pose: Pose::default(),
            noise: false,
            wet_edges: false,
            protect_texture: false,
            pressure_size: false,
            pressure_opacity: false,
            symmetry: Symmetry::Off,
            symmetry_centre: None,
            seed: 1,
        }
    }
}

impl BrushSettings {
    /// A hard-edged brush with no anti-aliasing.
    pub fn pencil() -> Self {
        Self {
            size: 1.0,
            hardness: 1.0,
            aliased: true,
            spacing: 0.1,
            ..Self::default()
        }
    }

    /// A hard square of `size` pixels that covers completely (Block).
    pub fn block(size: f32) -> Self {
        Self {
            tip: TipKind::Square,
            size: size.max(1.0),
            spacing: 0.05,
            ..Self::pencil()
        }
    }

    pub fn radius(&self) -> f32 {
        (self.size / 2.0).max(0.5)
    }

    /// Pixels between successive dabs.
    pub fn step(&self) -> f32 {
        (self.size * self.spacing).max(0.5)
    }

    /// Pixels touched by a dab of this size centred at `(x, y)`.
    pub fn dab_rect(&self, x: f32, y: f32) -> IRect {
        let r = self.radius() + 1.0;
        IRect::from_corners(
            (x - r).floor() as i32,
            (y - r).floor() as i32,
            (x + r).ceil() as i32,
            (y + r).ceil() as i32,
        )
    }

    /// Tip coverage (0..1) at distance `d` from the dab centre.
    pub fn coverage(&self, d: f32) -> f32 {
        self.coverage_sized(self.size, d)
    }

    /// As `coverage`, for a dab of another `size`.
    pub fn coverage_sized(&self, size: f32, d: f32) -> f32 {
        let r = (size / 2.0).max(0.5);
        if self.aliased {
            return if d <= r { 1.0 } else { 0.0 };
        }
        // One pixel of anti-aliasing at the rim.
        let edge = (r - d + 0.5).clamp(0.0, 1.0);
        let core = r * self.hardness.clamp(0.0, 1.0);
        if d <= core || r - core < 1.0 {
            return edge;
        }
        let t = ((r - d) / (r - core)).clamp(0.0, 1.0);
        edge.min(t * t * (3.0 - 2.0 * t))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coverage_falls_off_towards_the_rim() {
        let soft = BrushSettings {
            size: 20.0,
            hardness: 0.0,
            ..BrushSettings::default()
        };
        assert!(soft.coverage(0.0) > 0.99);
        assert!(soft.coverage(5.0) > 0.2 && soft.coverage(5.0) < 0.8);
        assert_eq!(soft.coverage(11.0), 0.0);
        let hard = BrushSettings {
            hardness: 1.0,
            ..soft
        };
        assert_eq!(hard.coverage(9.0), 1.0);
        assert_eq!(hard.coverage(10.0), 0.5);
    }

    #[test]
    fn old_settings_files_still_load() {
        let old = r#"{"size":30.0,"hardness":0.5,"opacity":0.7,"flow":1.0,"spacing":0.2}"#;
        let b: BrushSettings = serde_json::from_str(old).unwrap();
        assert_eq!((b.size, b.hardness, b.opacity), (30.0, 0.5, 0.7));
        assert_eq!(b.roundness, 1.0);
        assert_eq!(b.symmetry, Symmetry::Off);
    }
}
