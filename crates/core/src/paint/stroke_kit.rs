//! What a stroke does and what it takes with it.

use super::CloneSource;
use super::effect::Effect;
use super::mask_image::BrushImages;
use super::pen::Pen;
use super::similar::Similar;
use crate::color::Rgba8;
use crate::doc::Document;

#[derive(Clone, Debug)]
pub enum StrokeMode {
    Paint(Rgba8),
    Erase,
    /// Paints coverage onto the layer mask.
    Mask(u8),
    /// Paints coverage onto the selection itself (Quick Mask).
    Selection(u8),
    /// Copies pixels from somewhere else.
    Clone(Box<CloneSource>),
    /// Puts pixels back as they were, clear places included (History Brush).
    Restore(Box<CloneSource>),
    /// Reworks the pixels it passes over (blur, dodge and the like).
    Effect(Effect),
}

/// Extras a stroke can take: the brush pictures, the second colour for
/// colour jitter, and the pen pressure at the first dab.
#[derive(Clone, Debug)]
pub struct StrokeKit {
    pub images: BrushImages,
    pub background: Rgba8,
    pub pressure: f32,
    /// What else the pen tells at the first dab.
    pub pen: Option<Pen>,
    /// Pixels of the screen to a pixel of the picture, for smoothing.
    pub zoom: f32,
    /// How much of an erodible point is worn off, 0 to 1.
    pub wear: f32,
    /// Every dab has one colour, taken from here (Impressionist).
    pub daubs: Option<Box<CloneSource>>,
    /// Limits the stroke to colours like the one under the brush.
    pub similar: Option<Similar>,
    /// Blur and Sharpen: work from this picture instead of the layer alone.
    pub seen: Option<Box<Document>>,
    /// Keeps the effect tools gentle: Sharpen's Protect Detail, Dodge and
    /// Burn's Protect Tones, and the Sponge's Vibrance.
    pub gentle: bool,
}

impl Default for StrokeKit {
    fn default() -> Self {
        Self {
            images: BrushImages::default(),
            background: [255, 255, 255, 255],
            pressure: 1.0,
            pen: None,
            zoom: 1.0,
            wear: 0.0,
            daubs: None,
            similar: None,
            seen: None,
            gentle: false,
        }
    }
}
