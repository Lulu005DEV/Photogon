//! What Select and Mask can remember from one time to the next.

use photogon_core::segment::{Fit, Refine};
use serde::{Deserialize, Serialize};

use super::Output;

/// How the canvas shows what is selected.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Look {
    #[default]
    OnionSkin,
    MarchingAnts,
    Overlay,
    OnBlack,
    OnWhite,
    BlackWhite,
    OnLayers,
}

impl Look {
    pub const ALL: [(Self, &'static str); 7] = [
        (Self::OnionSkin, "Onion Skin"),
        (Self::MarchingAnts, "Marching Ants"),
        (Self::Overlay, "Overlay"),
        (Self::OnBlack, "On Black"),
        (Self::OnWhite, "On White"),
        (Self::BlackWhite, "Black & White"),
        (Self::OnLayers, "On Layers"),
    ];

    pub fn next(self) -> Self {
        let at = Self::ALL.iter().position(|l| l.0 == self).unwrap_or(0);
        Self::ALL[(at + 1) % Self::ALL.len()].0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub look: Look,
    /// Percent, for the looks that cover what is not selected.
    pub opacity: [f32; 4],
    pub radius: f32,
    pub smart: bool,
    pub smooth: f32,
    pub feather: f32,
    /// Percent.
    pub contrast: f32,
    /// Percent, outwards.
    pub shift: f32,
    pub decontaminate: bool,
    /// Percent.
    pub amount: f32,
    pub output: Output,
    pub remember: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            look: Look::default(),
            opacity: [50.0, 50.0, 100.0, 100.0],
            radius: 0.0,
            smart: false,
            smooth: 0.0,
            feather: 0.0,
            contrast: 0.0,
            shift: 0.0,
            decontaminate: false,
            amount: 100.0,
            output: Output::default(),
            remember: false,
        }
    }
}

impl Prefs {
    /// The opacity of the current look, where it has one.
    pub fn opacity_mut(&mut self) -> Option<&mut f32> {
        let at = match self.look {
            Look::OnionSkin => 0,
            Look::Overlay => 1,
            Look::OnBlack => 2,
            Look::OnWhite => 3,
            Look::MarchingAnts | Look::BlackWhite | Look::OnLayers => return None,
        };
        self.opacity.get_mut(at)
    }

    /// 0 to 1.
    pub fn cover(mut self) -> f32 {
        self.opacity_mut().map_or(1.0, |v| *v / 100.0)
    }

    /// The settings for a picture reduced by `factor`.
    pub fn fit(&self, factor: usize) -> Fit {
        let f = factor as f32;
        let least = if self.radius > 0.0 { 1.0 } else { 0.0 };
        Fit {
            edge: Refine {
                radius: (self.radius / f).max(least),
                smooth: self.smooth / f,
                feather: self.feather / f,
                contrast: self.contrast / 100.0,
                shift: self.shift,
            },
            smart: self.smart,
        }
    }
}
