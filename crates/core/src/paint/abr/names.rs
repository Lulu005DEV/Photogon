//! Names in a brush file: of brushes, folders, and the ways of blending.

use crate::io::psd::for_brushes::record;
use crate::io::psd::settings::{self, text};
use crate::paint::Meeting;

/// Names Photoshop translates come as `$$$/key=Name`.
pub(super) fn readable(name: &str) -> String {
    let name = name.trim_end_matches('\0').trim();
    let own = match name.strip_prefix("$$$/") {
        Some(rest) => rest.split_once('=').map_or(rest, |p| p.1),
        None => name,
    };
    own.trim().to_owned()
}

/// The folder of each preset, in the order of the presets. Folders inside
/// folders are joined by a slash.
pub(super) fn folders(body: &[u8]) -> Vec<String> {
    let Some(all) = record(body) else {
        return Vec::new();
    };
    let (mut open, mut out): (Vec<String>, Vec<String>) = Default::default();
    for d in settings::copies(&all, "hierarchy", "") {
        match d.class_id.as_str() {
            "Grup" => open.push(readable(&text(d, "Nm  ").unwrap_or_default())),
            "groupEnd" => {
                open.pop();
            }
            _ => out.push(open.join(" / ")),
        }
    }
    out
}

const MEETINGS: [(Meeting, &str); 10] = [
    (Meeting::Multiply, "Mltp"),
    (Meeting::Subtract, "Sbtr"),
    (Meeting::Darken, "Drkn"),
    (Meeting::Overlay, "Ovrl"),
    (Meeting::ColorDodge, "CDdg"),
    (Meeting::ColorBurn, "CBrn"),
    (Meeting::LinearBurn, "linearBurn"),
    (Meeting::HardMix, "hardMix"),
    (Meeting::LinearHeight, "linearHeight"),
    (Meeting::Height, "Hght"),
];

pub(super) fn meeting(name: &str) -> Meeting {
    if name == "blendSubtraction" {
        return Meeting::Subtract;
    }
    let known = MEETINGS.iter().find(|m| m.1 == name);
    known.map_or(Meeting::Multiply, |m| m.0)
}

pub(super) fn of_meeting(mode: Meeting) -> &'static str {
    MEETINGS
        .iter()
        .find(|m| m.0 == mode)
        .map_or("Mltp", |m| m.1)
}
