//! What happens to a picture's profile when it is opened.

use photogon_core::Document;
use photogon_core::cms::{Intent, Profile, Space, working};
use photogon_core::mode::ColorMode;

use super::{ColorSettings, Policy};

/// Something to ask about a picture that was opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    /// It has another profile than the working one.
    Mismatch,
    Missing,
}

/// Which policy a picture falls under, and the working profile it is
/// compared with.
pub(super) fn kind(doc: &Document) -> Option<(usize, Profile)> {
    let now = working();
    Some(match doc.info.mode {
        ColorMode::Rgb | ColorMode::Indexed(_) => (0, now.rgb.clone()),
        ColorMode::Cmyk => (1, now.cmyk.clone()?),
        ColorMode::Gray => (2, now.gray.profile()),
        _ => return None,
    })
}

/// The profile stored with a picture.
pub(super) fn embedded(doc: &Document) -> Option<Profile> {
    Profile::parse(doc.info.icc.as_ref()?).ok()
}

/// Applies the policy to a picture that was just read, or says what to ask.
/// `project` is one of Photogon's own files, in which no profile means sRGB.
pub fn arrive(set: &ColorSettings, doc: &mut Document, project: bool) -> Option<Asked> {
    let (which, target) = kind(doc)?;
    let policy = set.policies[which];
    let Some(own) = embedded(doc) else {
        if project {
            return None;
        }
        if set.ask_missing {
            return Some(Asked::Missing);
        }
        if policy != Policy::Off {
            // The numbers are taken for ones of the working space.
            let _ = doc.assign_profile(Some(&target));
        }
        return None;
    };
    if own.same(&target) {
        return None;
    }
    if set.ask_mismatch {
        return Some(Asked::Mismatch);
    }
    match policy {
        Policy::Off => drop_profile(doc),
        Policy::Preserve => {}
        Policy::Convert => convert(doc, &target, set.method.intent()),
    }
    None
}

pub(super) fn drop_profile(doc: &mut Document) {
    let _ = doc.assign_profile(None);
}

pub(super) fn convert(doc: &mut Document, target: &Profile, intent: Intent) {
    let fits = matches!(
        (&doc.info.mode, target.space()),
        (ColorMode::Rgb, Space::Rgb)
            | (ColorMode::Cmyk, Space::Cmyk)
            | (ColorMode::Gray, Space::Gray | Space::Rgb)
    );
    if fits {
        let _ = doc.convert_profile(target, intent);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tagged() -> Document {
        let mut doc = Document::new(8, 8, Some([200, 60, 40, 255]));
        let _ = doc.assign_profile(Some(&Profile::display_p3()));
        doc
    }

    #[test]
    fn a_different_profile_is_kept_dropped_converted_or_asked_about() {
        let mut set = ColorSettings::default();
        let mut doc = tagged();
        assert_eq!(arrive(&set, &mut doc, false), None);
        assert_eq!(doc.profile().description(), "Display P3");
        set.policies[0] = Policy::Off;
        let mut doc = tagged();
        arrive(&set, &mut doc, false);
        assert!(doc.info.icc.is_none());
        set.policies[0] = Policy::Convert;
        let mut doc = tagged();
        let before = doc.active_layer().map(|l| l.pixel8(3, 3));
        arrive(&set, &mut doc, false);
        assert!(doc.profile().is_srgb());
        assert_ne!(doc.active_layer().map(|l| l.pixel8(3, 3)), before);
        set.ask_mismatch = true;
        assert_eq!(arrive(&set, &mut tagged(), false), Some(Asked::Mismatch));
        set.ask_missing = true;
        let mut plain = Document::new(8, 8, None);
        assert_eq!(arrive(&set, &mut plain, false), Some(Asked::Missing));
        assert_eq!(arrive(&set, &mut plain, true), None);
    }
}
