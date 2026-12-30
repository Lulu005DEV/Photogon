//! Image > Mode: converting a document from one colour mode to another.

use std::sync::Arc;

use super::dither::{bitmap, indexed};
use super::{BitmapMethod, ColorMode, Duotone, Palette, PaletteKind};
use crate::cms::{Intent, Profile, Space, Way, working};
use crate::depth::{Depth, Px, over_white};
use crate::doc::{Document, LayerKind};

/// What to convert to, with the choices the conversion needs.
#[derive(Clone, Debug, PartialEq)]
pub enum ModeRequest {
    Rgb,
    Gray,
    /// Flattens the layers. `colors` is at most 256.
    Indexed {
        colors: usize,
        kind: PaletteKind,
        dither: bool,
    },
    /// Flattens the layers.
    Bitmap(BitmapMethod),
    Duotone(Duotone),
    Lab,
    Cmyk,
    /// Flattens the layers.
    Multichannel,
}

#[derive(Debug, thiserror::Error)]
pub enum ModeError {
    #[error("the press profile that CMYK mode needs could not be loaded")]
    NoPress,
    #[error("the picture's profile could not be used: {0}")]
    Profile(#[from] crate::cms::ProfileError),
}

impl Document {
    /// Converts every layer and sets the mode. Returns notes about anything
    /// the conversion changed beyond the colours (flattening, bit depth).
    pub fn convert_mode(&mut self, request: &ModeRequest) -> Result<Vec<String>, ModeError> {
        let mut notes = self.out_of_light(|doc| doc.turn_mode(request))?;
        let mode = &self.info.mode;
        let idle = self.layers().filter(|l| match &l.props.kind {
            LayerKind::Adjustment(a) => !mode.has_adjustment(a),
            _ => false,
        });
        let names: Vec<_> = idle.map(|l| format!("\"{}\"", l.props.name)).collect();
        if !names.is_empty() {
            notes.push(format!(
                "{} has no such adjustment, so these layers do nothing in it: {}.",
                mode.short(),
                names.join(", ")
            ));
        }
        Ok(notes)
    }

    fn turn_mode(&mut self, request: &ModeRequest) -> Result<Vec<String>, ModeError> {
        let mut notes = Vec::new();
        self.leave_32_bits(request, &mut notes);
        let old = self.info.mode.clone();
        match (&old, request) {
            (ColorMode::Cmyk, ModeRequest::Cmyk) | (ColorMode::Lab, ModeRequest::Lab) => {
                return Ok(notes);
            }
            (ColorMode::Multichannel, ModeRequest::Multichannel) => return Ok(notes),
            (_, ModeRequest::Multichannel) => {
                self.split_channels(&mut notes);
                return Ok(notes);
            }
            (ColorMode::Multichannel, _) => {
                if self.join_channels(request) {
                    return Ok(notes);
                }
            }
            (_, ModeRequest::Cmyk) => {
                self.finish_old(&old, false);
                self.become_cmyk(Way::default())?;
                return Ok(notes);
            }
            (_, ModeRequest::Lab) => {
                self.finish_old(&old, false);
                self.become_lab()?;
                return Ok(notes);
            }
            _ => {}
        }
        self.become_rgb();
        let old = self.info.mode.clone();
        let keeps_gray = matches!(request, ModeRequest::Gray | ModeRequest::Duotone(_));
        self.finish_old(&old, keeps_gray);
        let mode = match request {
            ModeRequest::Gray => {
                self.recolor(|b| ColorMode::Gray.finish(b));
                self.recolor_settings(|c| ColorMode::Gray.conform(c));
                ColorMode::Gray
            }
            ModeRequest::Duotone(duotone) => {
                self.recolor(|b| ColorMode::Gray.finish(b));
                self.recolor_settings(|c| ColorMode::Gray.conform(c));
                ColorMode::Duotone(duotone.clone())
            }
            ModeRequest::Indexed {
                colors,
                kind,
                dither,
            } => self.convert_indexed(*colors, *kind, *dither, &mut notes),
            ModeRequest::Bitmap(method) => self.convert_bitmap(*method, &mut notes),
            _ => ColorMode::Rgb,
        };
        self.info.mode = mode;
        self.settle_profile();
        Ok(notes)
    }

    /// Gray pictures get the gray working space, and what was gray becomes RGB
    /// in the RGB one. Nothing changes to the eye.
    fn settle_profile(&mut self) {
        let from = self.profile();
        let target = match self.info.mode {
            ColorMode::Gray => working().gray.profile(),
            ColorMode::Rgb if from.space() == Space::Gray => working().rgb.clone(),
            _ => return,
        };
        let same = from.same(&target);
        if !same && self.become_profiled(&target, Way::default().intent).is_ok() {
            let mode = self.info.mode.clone();
            self.recolor(|b| mode.finish(b));
        }
    }

    /// Makes the stored pixels what the old mode shows. A duotone's stored
    /// gray is what Grayscale and a new duotone want.
    fn finish_old(&mut self, old: &ColorMode, keeps_gray: bool) {
        if !(matches!(old, ColorMode::Duotone(_)) && keeps_gray) {
            self.recolor(|block| old.finish(block));
        }
        if !matches!(old, ColorMode::Cmyk | ColorMode::Lab) {
            self.info.mode = ColorMode::Rgb;
        }
    }

    /// Any picture as a CMYK one with the inks of `profile`.
    pub(crate) fn become_inks_with(
        &mut self,
        profile: &Profile,
        intent: Intent,
    ) -> Result<(), ModeError> {
        if self.depth == Depth::Float {
            self.set_depth(Depth::Sixteen);
        }
        let old = self.info.mode.clone();
        self.finish_old(&old, false);
        let way = Way {
            intent,
            ..Way::default()
        };
        self.become_inks_of(profile, way)
    }

    /// Only RGB and gray pictures have 32 bits.
    fn leave_32_bits(&mut self, request: &ModeRequest, notes: &mut Vec<String>) {
        let deep = matches!(
            request,
            ModeRequest::Cmyk | ModeRequest::Lab | ModeRequest::Multichannel
        );
        if deep && self.depth == Depth::Float {
            self.set_depth(Depth::Sixteen);
            notes.push("The image was reduced to 16 bits per channel.".into());
        }
    }

    /// Flattens to one 8-bit layer and lets `f` rewrite its pixels.
    fn flatten_for(&mut self, notes: &mut Vec<String>, f: impl FnOnce(&mut [Px], usize)) {
        if self.depth != Depth::Eight {
            self.set_depth(Depth::Eight);
            notes.push("The image was reduced to 8 bits per channel.".into());
        }
        let id = self.flatten_image();
        notes.push("The layers were flattened.".into());
        let canvas = self.canvas();
        if let Some(layer) = self.layer_mut(id) {
            let mut pixels = layer.pixels.read_rect(canvas);
            f(&mut pixels, canvas.w as usize);
            layer.pixels.write_rect(canvas, &pixels);
        }
        self.active = Some(id);
    }

    fn convert_indexed(
        &mut self,
        colors: usize,
        kind: PaletteKind,
        dither: bool,
        notes: &mut Vec<String>,
    ) -> ColorMode {
        let mut palette = None;
        self.flatten_for(notes, |pixels, width| {
            let table = match kind {
                PaletteKind::Adaptive => Palette::adaptive(pixels, colors),
                PaletteKind::Uniform => Palette::uniform(colors),
                PaletteKind::Web => Palette::web(),
            };
            indexed(pixels, width, &table, dither);
            palette = Some(table);
        });
        ColorMode::Indexed(Arc::new(
            palette.unwrap_or_else(|| Palette::new(Vec::new())),
        ))
    }

    fn convert_bitmap(&mut self, method: BitmapMethod, notes: &mut Vec<String>) -> ColorMode {
        self.flatten_for(notes, |pixels, width| {
            // Black and white has no transparency: lay the picture on white.
            for p in pixels.iter_mut() {
                *p = over_white(*p);
            }
            bitmap(pixels, width, method);
        });
        notes.push("Transparent areas were filled with white.".into());
        ColorMode::Bitmap
    }
}
