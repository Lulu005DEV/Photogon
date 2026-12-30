//! Warped text in a PSD: Photogon's settings and the file's, both ways.

use ag_psd::psd::{Orientation, Warp, WarpStyle as Theirs};

use crate::doc::{TextWarp, WarpStyle as Ours};

const NAMES: [(Theirs, Ours); 15] = [
    (Theirs::Arc, Ours::Arc),
    (Theirs::ArcLower, Ours::ArcLower),
    (Theirs::ArcUpper, Ours::ArcUpper),
    (Theirs::Arch, Ours::Arch),
    (Theirs::Bulge, Ours::Bulge),
    (Theirs::ShellLower, Ours::ShellLower),
    (Theirs::ShellUpper, Ours::ShellUpper),
    (Theirs::Flag, Ours::Flag),
    (Theirs::Wave, Ours::Wave),
    (Theirs::Fish, Ours::Fish),
    (Theirs::Rise, Ours::Rise),
    (Theirs::Fisheye, Ours::FishEye),
    (Theirs::Inflate, Ours::Inflate),
    (Theirs::Squeeze, Ours::Squeeze),
    (Theirs::Twist, Ours::Twist),
];

/// The file counts in percent.
fn part(v: Option<f64>) -> f32 {
    (v.unwrap_or(0.0) / 100.0) as f32
}

/// `None` when the text is not warped; an error when the warp has no
/// counterpart.
pub fn read(warp: Option<&Warp>) -> Result<Option<TextWarp>, ()> {
    let Some(warp) = warp else {
        return Ok(None);
    };
    let Some(theirs) = warp.style.filter(|s| *s != Theirs::None) else {
        return Ok(None);
    };
    let (_, style) = NAMES.iter().find(|(t, _)| *t == theirs).ok_or(())?;
    Ok(Some(TextWarp {
        style: *style,
        bend: part(warp.value),
        h_distort: part(warp.perspective),
        v_distort: part(warp.perspective_other),
        vertical: warp.rotate == Some(Orientation::Vertical),
    }))
}

pub fn write(warp: &TextWarp) -> Option<Warp> {
    let (style, _) = NAMES.iter().find(|(_, o)| *o == warp.style)?;
    let percent = |v: f32| Some((f64::from(v) * 100.0).round());
    Some(Warp {
        style: Some(*style),
        value: percent(warp.bend),
        perspective: percent(warp.h_distort),
        perspective_other: percent(warp.v_distort),
        rotate: Some(if warp.vertical {
            Orientation::Vertical
        } else {
            Orientation::Horizontal
        }),
        ..Warp::default()
    })
}
