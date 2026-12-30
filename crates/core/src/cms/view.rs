//! What the screen shows: the document's colours on an sRGB monitor, and
//! optionally as a press would print them (soft proof) with out-of-gamut
//! colours marked. Export never goes through this.

use super::aids::ViewAids;
use super::device::Device;
use super::{Eyes, Intent, Profile, ProfileError, ProofSetup, Transform};
use crate::depth::Px;
use crate::mode::{Plate, plate_values};
use crate::tile::InkPx;
use crate::transfer::{decode_pixel, encode_pixel};

/// How far a colour may move in a round trip through the proof profile
/// (0..1 per channel) before it counts as out of gamut. About 5/255, which
/// is above the interpolation error of the shipped press profile.
pub const GAMUT_TOLERANCE: f32 = 0.02;

/// The grey that marks out-of-gamut colours.
pub const GAMUT_MARK: [f32; 3] = [0.5, 0.5, 0.5];

/// Per-window view choices. These are not part of the document.
#[derive(Clone, Debug, PartialEq)]
pub struct ViewSettings {
    pub aids: ViewAids,
    /// Show one channel of the picture as gray.
    pub plate: Option<Plate>,
    pub proof: ProofSetup,
    /// Show colours as the proof device would print them.
    pub proof_colours: bool,
    pub gamut_warning: bool,
    /// What Gamut Warning paints over colours that cannot be printed.
    pub gamut_mark: [f32; 3],
    /// Shows a 32-bit picture brighter or darker, in stops. The picture stays
    /// as it is.
    pub exposure: f32,
}

impl ViewSettings {
    pub fn new(proof: ProofSetup) -> Self {
        Self {
            aids: ViewAids::default(),
            plate: None,
            proof,
            proof_colours: false,
            gamut_warning: false,
            gamut_mark: GAMUT_MARK,
            exposure: 0.0,
        }
    }

    /// True when the screen shows something other than the stored numbers.
    pub fn is_active(&self) -> bool {
        self.proof_colours || self.gamut_warning
    }
}

/// Multiplies the light of pixels as people know them.
fn brighten(block: &mut [Px], gain: f32) {
    if gain != 1.0 {
        for p in block {
            let [r, g, b, a] = decode_pixel(*p);
            *p = encode_pixel([r * gain, g * gain, b * gain, a]);
        }
    }
}

/// Prepared transforms for one document profile and one set of settings.
/// Building takes a moment; keep it while neither changes.
pub struct ViewTransform {
    to_screen: Option<Transform>,
    device: Option<Device>,
    proof_colours: bool,
    gamut_warning: bool,
    gamut_mark: [f32; 3],
    plate: Option<Plate>,
    gain: f32,
    eyes: Option<Eyes>,
}

impl ViewTransform {
    /// `None` when the screen can show the stored numbers as they are.
    pub fn build(doc: &Profile, settings: &ViewSettings) -> Result<Option<Self>, ProfileError> {
        let to_screen = (!doc.is_srgb())
            .then(|| Transform::rgb(doc, &Profile::srgb(), Intent::RelativeColorimetric))
            .transpose()?;
        let eyes = settings.proof.eyes.filter(|_| settings.proof_colours);
        let device = (settings.is_active() && settings.proof.eyes.is_none())
            .then(|| Device::new(doc, &settings.proof))
            .transpose()?;
        let gain = settings.exposure.exp2();
        let same = gain == 1.0 && settings.plate.is_none() && eyes.is_none();
        if to_screen.is_none() && device.is_none() && same {
            return Ok(None);
        }
        Ok(Some(Self {
            to_screen,
            device,
            proof_colours: settings.proof_colours,
            gamut_warning: settings.gamut_warning,
            gamut_mark: settings.gamut_mark,
            plate: settings.plate,
            gain,
            eyes,
        }))
    }

    /// One channel as gray, if the view shows only one. `whole` are the
    /// document's own values, amounts of light if `light`.
    pub fn one_channel(&self, light: bool, whole: impl FnOnce() -> Vec<InkPx>) -> Option<Vec<Px>> {
        let plate = self.plate?;
        let block = whole();
        let values = plate_values(plate, &block);
        let gray = |(p, v): (&InkPx, f32)| [v, v, v, p[3]];
        let mut out: Vec<Px> = block.iter().zip(values).map(gray).collect();
        if light {
            out.iter_mut().for_each(|p| *p = encode_pixel(*p));
        }
        brighten(&mut out, self.gain);
        Some(out)
    }

    /// A CMYK picture's own inks on the proof press, where the proof keeps its
    /// numbers.
    pub fn numbers(&self, whole: impl FnOnce() -> Vec<InkPx>) -> Option<Vec<Px>> {
        let device = self.device.as_ref()?;
        (self.proof_colours && device.takes_numbers()).then(|| device.show_numbers(whole()))
    }

    /// Converts straight-alpha document pixels to what the screen shows.
    pub fn apply(&self, block: &mut [Px]) {
        brighten(block, self.gain);
        let flagged = match &self.device {
            Some(d) if self.gamut_warning => Some(d.cannot(block, GAMUT_TOLERANCE)),
            _ => None,
        };
        match &self.device {
            Some(d) if self.proof_colours => d.show(block),
            _ => {
                if let Some(t) = &self.to_screen {
                    t.apply(block);
                }
            }
        }
        if let Some(eyes) = self.eyes {
            eyes.see(block);
        }
        if let Some(flags) = flagged {
            for (p, flag) in block.iter_mut().zip(flags) {
                if flag && p[3] > 0.0 {
                    p[..3].copy_from_slice(&self.gamut_mark);
                }
            }
        }
    }

    /// Which pixels the proof device cannot reproduce; `None` if no proof
    /// device is set up.
    pub fn out_of_gamut(&self, block: &[Px]) -> Option<Vec<bool>> {
        self.device
            .as_ref()
            .map(|d| d.cannot(block, GAMUT_TOLERANCE))
    }
}
