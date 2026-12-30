//! ICC profiles: parsing, the ones Photogon ships, and their descriptions.

use std::sync::Arc;

use moxcms::{ColorProfile, DataColorSpace, LocalizableString, ProfileText};

const SRGB: &[u8] = include_bytes!("../../assets/icc/sRGB.icc");
const CMYK: &[u8] = include_bytes!("../../assets/icc/FOGRA39L_coated.icc");

#[derive(Debug, thiserror::Error)]
pub enum ProfileError {
    #[error("this is not a usable ICC profile: {0}")]
    Invalid(String),
    #[error("could not build the color conversion: {0}")]
    Conversion(String),
}

/// What kind of colour a profile describes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Space {
    Rgb,
    Gray,
    Cmyk,
    Other,
}

/// A parsed profile together with the exact bytes it came from, so it can be
/// embedded in a file unchanged.
#[derive(Clone)]
pub struct Profile {
    pub(super) parsed: Arc<ColorProfile>,
    bytes: Arc<Vec<u8>>,
}

impl std::fmt::Debug for Profile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Profile({})", self.description())
    }
}

/// The PCS illuminant every ICC header carries: D50 as three s15Fixed16 numbers.
const D50: [u8; 12] = [0, 0, 0xF6, 0xD6, 0, 1, 0, 0, 0, 0, 0xD3, 0x2D];

/// Makes a generated profile acceptable to strict readers. ICC profiles must
/// be a multiple of four bytes long, with the length in the header, and carry
/// the exact D50 illuminant there; libpng discards a profile that does not.
fn padded(mut bytes: Vec<u8>) -> Vec<u8> {
    while !bytes.len().is_multiple_of(4) {
        bytes.push(0);
    }
    let size = u32::try_from(bytes.len()).unwrap_or(0).to_be_bytes();
    if let Some(head) = bytes.get_mut(..4) {
        head.copy_from_slice(&size);
    }
    if let Some(light) = bytes.get_mut(68..80) {
        light.copy_from_slice(&D50);
    }
    if let Some(date) = bytes.get_mut(DATE) {
        // Always the same, or a profile would differ from itself a second
        // later.
        date.copy_from_slice(&[7, 234, 0, 1, 0, 1, 0, 0, 0, 0, 0, 0]);
    }
    bytes
}

/// Where a profile says when it was made.
const DATE: std::ops::Range<usize> = 24..36;

impl Profile {
    pub fn parse(bytes: &[u8]) -> Result<Self, ProfileError> {
        let parsed = ColorProfile::new_from_slice(bytes)
            .map_err(|e| ProfileError::Invalid(e.to_string()))?;
        Ok(Self {
            parsed: Arc::new(parsed),
            bytes: Arc::new(bytes.to_vec()),
        })
    }

    pub(super) fn built(mut profile: ColorProfile, name: &str) -> Self {
        profile.description = Some(ProfileText::Localizable(vec![LocalizableString::new(
            "en".into(),
            "US".into(),
            name.into(),
        )]));
        // Encoding a profile this crate just built cannot fail.
        let bytes = padded(profile.encode().unwrap_or_default());
        Self {
            parsed: Arc::new(profile),
            bytes: Arc::new(bytes),
        }
    }

    /// sRGB, from the public-domain Argyll profile.
    pub fn srgb() -> Self {
        Self::parse(SRGB).unwrap_or_else(|_| Self::built(ColorProfile::new_srgb(), "sRGB"))
    }

    pub fn display_p3() -> Self {
        Self::built(ColorProfile::new_display_p3(), "Display P3")
    }

    /// Primaries and gamma of the common wide-gamut RGB space (AdobeRGB-compatible).
    pub fn wide_gamut() -> Self {
        Self::built(
            ColorProfile::new_adobe_rgb(),
            "Wide gamut RGB (AdobeRGB-compatible)",
        )
    }

    pub fn pro_photo() -> Self {
        Self::built(ColorProfile::new_pro_photo_rgb(), "ProPhoto-compatible RGB")
    }

    /// The press profile Photogon ships (FOGRA39L coated; see `assets/icc/README.md`).
    pub fn press_cmyk() -> Result<Self, ProfileError> {
        Self::parse(CMYK)
    }

    /// The profiles offered in the Assign and Convert dialogs.
    pub fn built_in() -> Vec<Self> {
        let mut all = vec![
            Self::srgb(),
            Self::display_p3(),
            Self::wide_gamut(),
            Self::pro_photo(),
        ];
        all.extend(Self::press_cmyk());
        all
    }

    pub fn bytes(&self) -> &Arc<Vec<u8>> {
        &self.bytes
    }

    pub fn space(&self) -> Space {
        match self.parsed.color_space {
            DataColorSpace::Rgb => Space::Rgb,
            DataColorSpace::Gray => Space::Gray,
            DataColorSpace::Cmyk => Space::Cmyk,
            _ => Space::Other,
        }
    }

    pub fn description(&self) -> String {
        match &self.parsed.description {
            Some(ProfileText::PlainString(s)) => s.clone(),
            Some(ProfileText::Description(d)) if !d.ascii_string.is_empty() => {
                d.ascii_string.clone()
            }
            Some(ProfileText::Description(d)) => d.unicode_string.clone(),
            Some(ProfileText::Localizable(items)) => {
                items.first().map(|l| l.value.clone()).unwrap_or_default()
            }
            None => String::new(),
        }
        .trim()
        .to_owned()
    }

    /// The profile as an RGB one for pixel data held as red, green and blue.
    /// A gray profile becomes sRGB primaries with the gray curve, so a
    /// grayscale picture keeps its tone curve. Other kinds have no RGB form.
    pub(super) fn rgb_form(&self) -> Option<Arc<ColorProfile>> {
        match self.space() {
            // The built-in sRGB has a formula for its curve, which lets values
            // outside 0..1 through a conversion; the shipped file has a table.
            Space::Rgb if self.is_srgb() => Some(Arc::new(ColorProfile::new_srgb())),
            Space::Rgb => Some(self.parsed.clone()),
            Space::Gray => {
                let curve = self.parsed.gray_trc.clone()?;
                let mut rgb = ColorProfile::new_srgb();
                // This would speak louder than the curves.
                rgb.cicp = None;
                rgb.red_trc = Some(curve.clone());
                rgb.green_trc = Some(curve.clone());
                rgb.blue_trc = Some(curve);
                Some(Arc::new(rgb))
            }
            _ => None,
        }
    }

    /// Whether two profiles say the same, whenever they were made.
    pub fn same(&self, other: &Self) -> bool {
        let (a, b) = (self.bytes.as_slice(), other.bytes.as_slice());
        let rest = |v: &[u8]| v.get(DATE.end..).map(<[u8]>::to_vec);
        Arc::ptr_eq(&self.bytes, &other.bytes)
            || a == b
            || self.is_srgb() && other.is_srgb()
            || a.len() == b.len()
                && a.get(..DATE.start) == b.get(..DATE.start)
                && rest(a) == rest(b)
    }

    /// Whether this is sRGB, which needs no conversion for the screen.
    pub fn is_srgb(&self) -> bool {
        *self.bytes == SRGB || self.description().to_ascii_lowercase().starts_with("srgb")
    }
}
