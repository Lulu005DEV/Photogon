//! Smart filters as Photoshop keeps them. A filter that Photoshop does not
//! have, or whose settings it could not hold, has no record.

use super::color::rgb;
use super::desc::{Desc, Val};
use super::filters_fx::table;
use super::filters_tone::adjustment;
use super::modes::choice;
use crate::automate::readable;
use crate::color::Rgba8;
use crate::doc::{SmartFilter, SmartWork};
use crate::filter::Filter;
use crate::filter::fx::FxKind;

/// Name, number and settings of a filter.
pub(super) type Record = (&'static str, i32, Option<Desc>);

pub(super) const fn letters(l: &[u8; 4]) -> i32 {
    i32::from_be_bytes(*l)
}

pub(super) fn whole(v: f32) -> Val {
    Val::Int(v.round() as i32)
}

/// The filters that Photogon describes one by one.
fn plain(f: &Filter) -> Option<Record> {
    let px = Val::px;
    let d = |class: &str, name: &'static str| Desc::named(class, name);
    Some(match *f {
        Filter::GaussianBlur { radius } => {
            let own = d("GsnB", "Gaussian Blur").with("Rds ", px(radius));
            ("Gaussian Blur", letters(b"GsnB"), Some(own))
        }
        Filter::BoxBlur { radius } => {
            let own = d("boxblur", "Box Blur").with("Rds ", px(radius as f32));
            ("Box Blur", 840, Some(own))
        }
        Filter::MotionBlur { angle, distance } => {
            let own = d("MtnB", "Motion Blur").with("Angl", whole(angle));
            let own = own.with("Dstn", px(distance as f32));
            ("Motion Blur", letters(b"MtnB"), Some(own))
        }
        // Photoshop's Sharpen has no settings.
        Filter::Sharpen { amount } if (amount - 0.5).abs() < 0.01 => {
            ("Sharpen", letters(b"Shrp"), None)
        }
        Filter::UnsharpMask {
            radius,
            amount,
            threshold,
        } => {
            let own = d("UnsM", "Unsharp Mask")
                .with("Amnt", Val::percent(amount * 100.0))
                .with("Rds ", px(radius))
                .with("Thsh", Val::Int(i32::from(threshold)));
            ("Unsharp Mask", letters(b"UnsM"), Some(own))
        }
        Filter::HighPass { radius } => {
            let own = d("HghP", "High Pass").with("Rds ", px(radius));
            ("High Pass", letters(b"HghP"), Some(own))
        }
        Filter::AddNoise {
            amount,
            gaussian,
            monochrome,
        } => {
            let kind = if gaussian { "Gsn " } else { "Unfr" };
            let own = d("AdNs", "Add Noise")
                .with("Dstr", Val::pick("Dstr", kind))
                .with("Nose", Val::percent(amount * 100.0))
                .with("Mnch", Val::Bool(monochrome))
                .with("FlRs", Val::Int(1));
            ("Add Noise", letters(b"AdNs"), Some(own))
        }
        Filter::Median { radius } => {
            let own = d("Mdn ", "Median").with("Rds ", px(radius as f32));
            ("Median", letters(b"Mdn "), Some(own))
        }
        Filter::Mosaic { cell } => {
            let own = d("Msc ", "Mosaic").with("ClSz", px(cell as f32));
            ("Mosaic", letters(b"Msc "), Some(own))
        }
        Filter::Emboss {
            angle,
            height,
            amount,
        } => {
            let own = d("Embs", "Emboss")
                .with("Angl", whole(angle))
                .with("Hght", whole(height))
                .with("Amnt", whole(amount * 100.0));
            ("Emboss", letters(b"Embs"), Some(own))
        }
        Filter::FindEdges => ("Find Edges", letters(b"FndE"), None),
        _ => return None,
    })
}

/// What the filters of a layer are painted with where they ask for the
/// foreground and background colors.
fn inks(f: &SmartFilter) -> [Rgba8; 2] {
    let at = |v: &[f32]| [v[0], v[1], v[2], 1.0].map(|v| (v * 255.0).round() as u8);
    match f.filter() {
        Some(Filter::Fx(fx)) => match fx.kind {
            FxKind::Clouds | FxKind::DifferenceClouds | FxKind::Fibres => {
                [at(&fx.values[..3]), at(&fx.values[3..6])]
            }
            _ => [[0, 0, 0, 255], [255; 4]],
        },
        _ => [[0, 0, 0, 255], [255; 4]],
    }
}

/// One filter in the list. `Err` has the name of one that cannot be kept.
fn record(f: &SmartFilter) -> Result<Desc, String> {
    let found = match &f.work {
        SmartWork::Filter(Filter::Fx(fx)) => table(fx).ok_or_else(|| fx.kind.label().to_owned()),
        SmartWork::Filter(filter) => plain(filter).ok_or_else(|| readable(&format!("{filter:?}"))),
        SmartWork::Develop(_) => Err("Camera Raw Filter".into()),
        SmartWork::Liquify(_) => Err("Liquify".into()),
        SmartWork::Large(work) => Err(work.name().into()),
        SmartWork::Adjust(a) => adjustment(a).ok_or_else(|| readable(&format!("{a:?}"))),
    };
    let (name, id, settings) = found?;
    let [front, back] = inks(f);
    let blending = Desc::new("blendOptions")
        .with("Opct", Val::percent(f.opacity * 100.0))
        .with("Md  ", choice(f.blend));
    // An ellipsis for the ones that open a window, as in the menu.
    let label = if settings.is_some() {
        format!("{name}...")
    } else {
        name.to_owned()
    };
    Ok(Desc::new("filterFX")
        .with("Nm  ", Val::Text(label))
        .with("blendOptions", Val::Obj(blending))
        .with("enab", Val::Bool(f.enabled))
        .with("hasoptions", Val::Bool(true))
        .with("FrgC", rgb(front))
        .with("BckC", rgb(back))
        .maybe("Fltr", settings.map(Val::Obj))
        .with("filterID", Val::Int(id)))
}

/// All the filters of a layer.
pub fn list(filters: &[SmartFilter], off: bool, mask_off: bool) -> Result<Desc, String> {
    let all: Result<Vec<Desc>, String> = filters.iter().map(record).collect();
    Ok(Desc::new("filterFXStyle")
        .with("enab", Val::Bool(!off))
        .with("validAtPosition", Val::Bool(true))
        .with("filterMaskEnable", Val::Bool(!mask_off))
        .with("filterMaskLinked", Val::Bool(true))
        .with("filterMaskExtendWithWhite", Val::Bool(true))
        .with("filterFXList", Val::list(all?)))
}
