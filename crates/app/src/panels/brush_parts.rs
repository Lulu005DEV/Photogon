//! The parts a brush is made of, as Brush Settings lists them, and what
//! ticking or unticking each one does to the brush.

use photogon_core::paint::{BrushSettings, ColourDynamics, Control, Dynamics, Scatter};

/// A row of the list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Part {
    #[default]
    Tip,
    Shape,
    Scattering,
    Texture,
    Dual,
    Color,
    Transfer,
    Pose,
    Noise,
    WetEdges,
    BuildUp,
    Smoothing,
    ProtectTexture,
    Symmetry,
}

impl Part {
    pub const ALL: [(Self, &'static str); 14] = [
        (Self::Tip, "Brush Tip Shape"),
        (Self::Shape, "Shape Dynamics"),
        (Self::Scattering, "Scattering"),
        (Self::Texture, "Texture"),
        (Self::Dual, "Dual Brush"),
        (Self::Color, "Color Dynamics"),
        (Self::Transfer, "Transfer"),
        (Self::Pose, "Brush Pose"),
        (Self::Noise, "Noise"),
        (Self::WetEdges, "Wet Edges"),
        (Self::BuildUp, "Build-up"),
        (Self::Smoothing, "Smoothing"),
        (Self::ProtectTexture, "Protect Texture"),
        (Self::Symmetry, "Symmetry"),
    ];

    /// Parts that are only on or off have no page of settings.
    pub fn has_page(self) -> bool {
        !matches!(
            self,
            Self::Noise | Self::WetEdges | Self::BuildUp | Self::ProtectTexture
        )
    }

    /// Whether the brush uses this part; `None` for those with no tick box.
    pub fn is_on(self, b: &BrushSettings) -> Option<bool> {
        Some(match self {
            Self::Tip | Self::Symmetry => return None,
            Self::Shape => b.dynamics.shape_active(),
            Self::Scattering => b.scatter.amount > 0.0 || b.scatter.count > 1,
            Self::Texture => b.texture.enabled,
            Self::Dual => b.dual.enabled,
            Self::Color => b.colour.is_active(),
            Self::Transfer => b.dynamics.transfer_active(),
            Self::Pose => b.pose.enabled,
            Self::Noise => b.noise,
            Self::WetEdges => b.wet_edges,
            Self::BuildUp => b.build_up,
            Self::Smoothing => b.smoothing > 0.0,
            Self::ProtectTexture => b.protect_texture,
        })
    }

    /// Switches the part on or off. A part that is nothing but amounts comes
    /// back as it was (`kept`), or with a setting that can be seen.
    pub fn switch(self, b: &mut BrushSettings, on: bool, kept: Option<BrushSettings>) {
        let kept = kept.filter(|k| self.is_on(k) == Some(true));
        match self {
            Self::Tip | Self::Symmetry => {}
            Self::Texture => b.texture.enabled = on,
            Self::Dual => b.dual.enabled = on,
            Self::Pose => b.pose.enabled = on,
            Self::Noise => b.noise = on,
            Self::WetEdges => b.wet_edges = on,
            Self::BuildUp => b.build_up = on,
            Self::ProtectTexture => b.protect_texture = on,
            Self::Smoothing if on => b.smoothing = kept.map_or(0.1, |k| k.smoothing),
            Self::Smoothing => b.smoothing = 0.0,
            Self::Scattering if on => {
                b.scatter = kept.map_or(
                    Scatter {
                        amount: 1.0,
                        ..b.scatter
                    },
                    |k| k.scatter,
                );
            }
            Self::Scattering => (b.scatter.amount, b.scatter.count) = (0.0, 1),
            Self::Color if on => {
                let mixing = ColourDynamics {
                    foreground_background: 0.5,
                    ..ColourDynamics::default()
                };
                b.colour = kept.map_or(mixing, |k| k.colour);
            }
            Self::Color => b.colour = ColourDynamics::default(),
            Self::Shape if on => {
                let d = kept.map_or(
                    Dynamics {
                        size: Control::Pressure,
                        ..Dynamics::default()
                    },
                    |k| k.dynamics,
                );
                b.dynamics = Dynamics {
                    flow: b.dynamics.flow,
                    flow_jitter: b.dynamics.flow_jitter,
                    flow_min: b.dynamics.flow_min,
                    opacity: b.dynamics.opacity,
                    opacity_jitter: b.dynamics.opacity_jitter,
                    opacity_min: b.dynamics.opacity_min,
                    wet: b.dynamics.wet,
                    mix: b.dynamics.mix,
                    ..d
                };
            }
            Self::Shape => b.dynamics.clear_shape(),
            Self::Transfer if on => {
                let d = &mut b.dynamics;
                d.opacity = Control::Pressure;
                if let Some(k) = kept {
                    (d.opacity, d.flow) = (k.dynamics.opacity, k.dynamics.flow);
                    d.opacity_jitter = k.dynamics.opacity_jitter;
                    d.opacity_min = k.dynamics.opacity_min;
                    d.flow_jitter = k.dynamics.flow_jitter;
                    d.flow_min = k.dynamics.flow_min;
                    (d.wet, d.mix) = (k.dynamics.wet, k.dynamics.mix);
                }
            }
            Self::Transfer => b.dynamics.clear_transfer(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ticked_part_is_on_an_unticked_one_off_and_ticking_again_restores_it() {
        for (part, name) in Part::ALL {
            let mut b = BrushSettings::default();
            if part.is_on(&b).is_none() {
                continue;
            }
            assert_eq!(part.is_on(&b), Some(false), "{name}");
            part.switch(&mut b, true, None);
            assert_eq!(part.is_on(&b), Some(true), "{name}");
            b.scatter.amount *= 3.0;
            b.colour.foreground_background *= 0.5;
            let before = b;
            part.switch(&mut b, false, None);
            assert_eq!(part.is_on(&b), Some(false), "{name}");
            part.switch(&mut b, true, Some(before));
            assert_eq!(part.is_on(&b), Some(true), "{name}");
            assert_eq!(b.dynamics, before.dynamics, "{name}");
        }
    }
}
