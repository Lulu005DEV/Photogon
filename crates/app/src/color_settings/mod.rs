//! Edit > Color Settings: working spaces, what to do with profiles that do
//! not match, and how colors are converted.

mod dialog;
mod pasting;
mod policy;
mod profiles;
pub mod proof;
mod proof_saved;
mod question;

use std::path::PathBuf;

use photogon_core::cms::{Intent, Profile, Space, TYPE_GAMMA, Tone, Working, work_with};
use serde::{Deserialize, Serialize};

pub use dialog::{ColorDialog, show};
pub use pasting::{PasteQuestion, show as show_paste};
pub use policy::{Asked, arrive};
pub use profiles::{Listed, all as all_profiles};
pub use proof::{ProofDialog, show as show_proof};
pub use proof_saved::SavedProof;
pub use question::{ProfileQuestion, show as show_question};

use crate::app::PhotogonApp;

/// Which profile, in a way that can be written down.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pick {
    /// One Photogon has itself, by its name.
    BuiltIn(String),
    File(PathBuf),
}

impl Pick {
    /// The profile, if it is for `space` and still there.
    pub fn read(&self, space: Space) -> Option<Profile> {
        let found = match self {
            Self::BuiltIn(name) => Profile::built_in()
                .into_iter()
                .find(|p| p.description() == *name),
            Self::File(path) => Profile::parse(&std::fs::read(path).ok()?).ok(),
        };
        found.filter(|p| p.space() == space)
    }
}

/// What to do with a picture whose profile is not the working one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Policy {
    Off,
    #[default]
    Preserve,
    Convert,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Method {
    Perceptual,
    Saturation,
    #[default]
    Relative,
    Absolute,
}

impl Method {
    pub const ALL: [Self; 4] = [
        Self::Perceptual,
        Self::Saturation,
        Self::Relative,
        Self::Absolute,
    ];

    pub fn intent(self) -> Intent {
        match self {
            Self::Perceptual => Intent::Perceptual,
            Self::Saturation => Intent::Saturation,
            Self::Relative => Intent::RelativeColorimetric,
            Self::Absolute => Intent::AbsoluteColorimetric,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ColorSettings {
    /// What this set is called.
    pub name: String,
    pub rgb: Pick,
    pub cmyk: Pick,
    pub gray: Tone,
    pub spot: Tone,
    /// For RGB, CMYK and gray pictures.
    pub policies: [Policy; 3],
    pub ask_mismatch: bool,
    pub ask_paste: bool,
    pub ask_missing: bool,
    pub method: Method,
    pub black_point: bool,
    /// Whether the edges of type are mixed with a gamma, and which.
    pub type_gamma_on: bool,
    pub type_gamma: f32,
}

impl Default for ColorSettings {
    fn default() -> Self {
        let cmyk = Profile::press_cmyk().map_or_else(|_| String::new(), |p| p.description());
        Self {
            name: "General".into(),
            rgb: Pick::BuiltIn(Profile::srgb().description()),
            cmyk: Pick::BuiltIn(cmyk),
            gray: Tone::Srgb,
            spot: Tone::Srgb,
            policies: [Policy::Preserve; 3],
            ask_mismatch: false,
            ask_paste: false,
            ask_missing: false,
            method: Method::Relative,
            black_point: true,
            type_gamma_on: true,
            type_gamma: TYPE_GAMMA,
        }
    }
}

impl ColorSettings {
    /// The sets to start from.
    pub fn ready_made() -> Vec<Self> {
        let general = Self::default();
        let web = Self {
            name: "Web and Screens".into(),
            policies: [Policy::Convert, Policy::Preserve, Policy::Convert],
            gray: Tone::Gamma(220),
            ask_mismatch: true,
            ask_missing: true,
            ..general.clone()
        };
        let print = Self {
            name: "Coated Paper".into(),
            rgb: Pick::BuiltIn(Profile::wide_gamut().description()),
            gray: Tone::Gain(15),
            spot: Tone::Gain(15),
            ask_mismatch: true,
            ask_paste: true,
            ask_missing: true,
            ..general.clone()
        };
        vec![general, web, print]
    }

    /// These settings with their profiles, and what could not be found. The
    /// usual profile stands in for those.
    fn working(&self) -> (Working, Vec<String>) {
        let usual = Working::default();
        let mut lost = Vec::new();
        let mut read = |pick: &Pick, space, name: &str| {
            let found = pick.read(space);
            if found.is_none() {
                lost.push(format!(
                    "The {name} working space could not be read, so the usual one is used."
                ));
            }
            found
        };
        let rgb = read(&self.rgb, Space::Rgb, "RGB");
        let cmyk = read(&self.cmyk, Space::Cmyk, "CMYK");
        let made = Working {
            rgb: rgb.unwrap_or(usual.rgb),
            cmyk: cmyk.or(usual.cmyk),
            gray: self.gray,
            spot: self.spot,
            intent: self.method.intent(),
            black_point: self.black_point,
            type_gamma: self
                .type_gamma_on
                .then_some(self.type_gamma.clamp(1.0, 2.2)),
        };
        (made, lost)
    }

    /// Uses them from here on. Returns what was wrong with them.
    pub fn put_to_use(&self) -> Vec<String> {
        let (working, mut lost) = self.working();
        if !work_with(working.clone()) {
            lost.push("The CMYK profile cannot be printed with, so the usual one is used.".into());
            work_with(Working {
                cmyk: Working::default().cmyk,
                ..working
            });
        }
        lost
    }
}

impl PhotogonApp {
    /// Takes over new color settings: every picture is drawn again.
    pub fn use_color_settings(&mut self, new: ColorSettings) {
        if new != self.settings.color {
            self.settings.color = new;
            let lost = self.settings.color.put_to_use();
            self.warn("Color Settings", lost);
        }
        self.draw_all_again();
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn every_ready_made_set_can_be_used_and_written_down() {
        for set in ColorSettings::ready_made() {
            let (working, lost) = set.working();
            assert!(lost.is_empty(), "{}: {lost:?}", set.name);
            assert_eq!(working.cmyk.unwrap().space(), Space::Cmyk);
            let text = serde_json::to_string(&set).unwrap();
            assert_eq!(serde_json::from_str::<ColorSettings>(&text).unwrap(), set);
        }
    }

    #[test]
    fn a_profile_that_is_gone_is_replaced_and_said_so() {
        let set = ColorSettings {
            rgb: Pick::File("/nowhere/at/all.icc".into()),
            ..Default::default()
        };
        let (working, lost) = set.working();
        assert!(working.rgb.is_srgb());
        assert_eq!(lost.len(), 1, "{lost:?}");
    }
}
