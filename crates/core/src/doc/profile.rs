//! Assigning and converting the document's colour profile.

use std::sync::Arc;

use super::Document;
use super::recolor::recolor_8bit;
use crate::cms::{Intent, Profile, ProfileError, Space, Transform};
use crate::depth::Depth;
use crate::mode::{ColorMode, ModeRequest};

impl Document {
    /// The RGB profile the picture is drawn in: the stored one, or sRGB when
    /// untagged, when the stored bytes cannot be read, and for pictures that
    /// are not RGB (`render_look` gives those in sRGB).
    pub fn profile(&self) -> Profile {
        if matches!(
            self.info.mode,
            ColorMode::Cmyk | ColorMode::Lab | ColorMode::Multichannel
        ) {
            return Profile::srgb();
        }
        match &self.info.icc {
            Some(bytes) => Profile::parse(bytes).unwrap_or_else(|_| Profile::srgb()),
            None => Profile::srgb(),
        }
    }

    /// Whether a profile for this kind of color can describe the pixels.
    pub fn can_be_in(&self, space: Space) -> bool {
        match self.info.mode {
            ColorMode::Cmyk => space == Space::Cmyk,
            ColorMode::Lab | ColorMode::Multichannel => false,
            ColorMode::Rgb | ColorMode::Indexed(_) => space == Space::Rgb,
            _ => matches!(space, Space::Rgb | Space::Gray),
        }
    }

    /// Changes which profile the numbers are said to be in, without touching
    /// them. `None` removes the tag. It has to be for the kind of color the
    /// picture has.
    pub fn assign_profile(&mut self, profile: Option<&Profile>) -> Result<(), ProfileError> {
        if let Some(p) = profile.filter(|p| !self.can_be_in(p.space())) {
            return Err(ProfileError::Conversion(format!(
                "\"{}\" is for another kind of color, so it cannot describe these pixels",
                p.description()
            )));
        }
        self.info.icc = profile
            .filter(|p| !p.is_srgb())
            .map(|p| Arc::clone(p.bytes()));
        Ok(())
    }

    /// `assign_profile`, and sRGB is written down too: a new picture says which
    /// colors it has, as Photoshop's do.
    pub fn tag_profile(&mut self, profile: &Profile) -> Result<(), ProfileError> {
        self.assign_profile(Some(profile))?;
        self.info.icc = Some(Arc::clone(profile.bytes()));
        Ok(())
    }

    /// Converts every pixel (and the colours kept in text, shape and effect
    /// settings) to `target`, so the picture looks the same in the new
    /// profile, and tags the document with it. 32-bit documents keep values
    /// outside 0..1; the other depths clip to the target's range. With a
    /// profile for other colors than it has it changes its mode.
    pub fn convert_profile(
        &mut self,
        target: &Profile,
        intent: Intent,
    ) -> Result<(), ProfileError> {
        if matches!(self.info.mode, ColorMode::Multichannel) || target.space() == Space::Other {
            return Err(ProfileError::Conversion(format!(
                "\"{}\" does not go with this picture; use Image > Mode to change the color mode",
                target.description()
            )));
        }
        let failed = |e: crate::mode::ModeError| ProfileError::Conversion(e.to_string());
        if target.space() == Space::Cmyk {
            return self.become_inks_with(target, intent).map_err(failed);
        }
        if target.space() == Space::Gray && self.info.mode != ColorMode::Gray {
            self.convert_mode(&ModeRequest::Gray).map_err(failed)?;
        }
        if matches!(self.info.mode, ColorMode::Cmyk | ColorMode::Lab) {
            self.become_rgb_of(target);
            return Ok(());
        }
        self.out_of_light(|doc| doc.become_profiled(target, intent))
    }

    pub(crate) fn become_profiled(
        &mut self,
        target: &Profile,
        intent: Intent,
    ) -> Result<(), ProfileError> {
        let from = self.profile();
        let make = if self.depth == Depth::Float {
            Transform::rgb_extended
        } else {
            Transform::rgb
        };
        let wide = make(&from, target, intent)?;
        self.recolor(|block| wide.apply(block));
        let small = Transform::rgb(&from, target, intent)?;
        self.recolor_settings(|c| recolor_8bit(c, |b| small.apply(b)));
        self.assign_profile(Some(target))
    }
}
