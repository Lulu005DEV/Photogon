//! Colour management with ICC profiles, using the `moxcms` crate.
//!
//! A document's pixels are in the profile stored in `DocInfo::icc`, or in
//! sRGB when there is none. Conversions between profiles run in 32-bit
//! floating point so 16-bit and HDR documents keep their precision.

mod aids;
mod device;
mod gray_curve;
pub(crate) mod link;
mod link_curve;
mod paper;
mod press;
mod print;
mod profile;
mod proof;
mod tone;
mod transform;
mod view;
mod way;
pub mod wide;
mod working;

pub use aids::{QuickMaskLook, ViewAids};
pub use device::through_inks;
pub use gray_curve::{GrayCurve, gray_curve};
pub use press::{Press, press, press_for};
pub use print::PrintColors;
pub use profile::{Profile, ProfileError, Space};
pub use proof::{Eyes, ProofSetup, Shows, default_proof};
pub use tone::Tone;
pub use transform::{Intent, Transform};
pub use view::{GAMUT_MARK, GAMUT_TOLERANCE, ViewSettings, ViewTransform};
pub use way::{Middle, Way};
pub use working::{TYPE_GAMMA, Working, work_with, working};
