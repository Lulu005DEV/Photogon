//! Smart filters from a PSD: the ones that Photogon has too.

use ag_psd::descriptor::{Descriptor, DescriptorValue as V, parse_color};

use super::filter_table::{How, Known, all, letters};
use super::filters_tone_in::adjustment;
use super::fx::Notes;
use super::raw::Cursor;
use super::settings::{choice, inner, number, numbers, yes};
use crate::blend::BlendMode;
use crate::doc::{SmartFilter, SmartWork};
use crate::filter::Filter;
use crate::filter::fx::{Fx, FxKind};

pub(super) fn num(d: &Descriptor, key: &str) -> f32 {
    number(d, key).unwrap_or(0.0) as f32
}

/// The filters that Photogon describes one by one.
fn plain(id: i32, d: &Descriptor) -> Option<Filter> {
    let n = |key: &str| num(d, key);
    let px = |key: &str| n(key).max(1.0).round() as u32;
    Some(match id {
        i if i == letters(b"GsnB") => Filter::GaussianBlur { radius: n("Rds ") },
        // 697 was a guess of earlier versions of Photogon.
        697 | 840 => Filter::BoxBlur { radius: px("Rds ") },
        i if i == letters(b"MtnB") => Filter::MotionBlur {
            angle: n("Angl"),
            distance: px("Dstn"),
        },
        i if i == letters(b"Shrp") => Filter::Sharpen { amount: 0.5 },
        i if i == letters(b"UnsM") => Filter::UnsharpMask {
            radius: n("Rds "),
            amount: n("Amnt") / 100.0,
            threshold: n("Thsh").clamp(0.0, 255.0) as u8,
        },
        i if i == letters(b"HghP") => Filter::HighPass { radius: n("Rds ") },
        i if i == letters(b"AdNs") => Filter::AddNoise {
            amount: n("Nose") / 100.0,
            gaussian: choice(d, "Dstr") == Some("Gsn "),
            monochrome: yes(d, "Mnch") == Some(true),
        },
        i if i == letters(b"Mdn ") => Filter::Median { radius: px("Rds ") },
        i if i == letters(b"Msc ") => Filter::Mosaic { cell: px("ClSz") },
        i if i == letters(b"Embs") => Filter::Emboss {
            angle: n("Angl"),
            height: n("Hght"),
            amount: n("Amnt") / 100.0,
        },
        i if i == letters(b"FndE") => Filter::FindEdges,
        _ => return None,
    })
}

fn slots(known: &Known, d: &Descriptor, fx: &mut Fx) {
    for slot in known.slots {
        let found = match slot.how {
            How::Pick(_, names) => {
                let own = choice(d, slot.key);
                own.and_then(|own| names.iter().position(|n| *n == own))
                    .map(|i| i as f32)
            }
            _ => number(d, slot.key).map(|v| v as f32),
        };
        if let Some(v) = found {
            fx.values[slot.at] = v;
        }
    }
}

/// Settings whose place is not a plain slot; see `write/filters.rs`.
fn rest(d: &Descriptor, fx: &mut Fx) {
    let v = &mut fx.values;
    match fx.kind {
        FxKind::LensFlare => {
            if let Some(at) = inner(d, "FlrC") {
                (v[1], v[2]) = (num(at, "Hrzn") * 100.0, num(at, "Vrtc") * 100.0);
            }
        }
        FxKind::Maximum | FxKind::Minimum => {
            let round = choice(d, "preserveShape") == Some("roundness");
            v[1] = f32::from(u8::from(!round));
        }
        FxKind::Custom => {
            for (to, from) in v.iter_mut().zip(numbers(d, "Mtrx").into_iter().take(25)) {
                *to = from;
            }
        }
        FxKind::ShadowsHighlights => {
            // Without any the file says that nobody changed them.
            for (key, [much, wide, radius]) in [("sdwM", [0, 2, 3]), ("hglM", [1, 4, 5])] {
                if let Some(t) = inner(d, key) {
                    (v[much], v[wide]) = (num(t, "Amnt"), num(t, "Wdth"));
                    v[radius] = num(t, "Rds ");
                }
            }
        }
        FxKind::SmartSharpen => {
            let fade = |key| inner(d, key).map_or(0.0, |t| num(t, "Amnt"));
            (v[5], v[6]) = (fade("sdwM"), fade("hglM"));
            if d.get("noiseReduction").is_none() {
                v[4] = 0.0;
            }
        }
        _ => {}
    }
}

fn reduce_noise(d: &Descriptor) -> Fx {
    let mut fx = Fx::new(FxKind::ReduceNoise);
    if let Some(V::List(all)) = d.get("channelDenoise")
        && let Some(V::Descriptor(first)) = all.first()
    {
        (fx.values[0], fx.values[1]) = (num(first, "Amnt"), num(first, "EdgF"));
    }
    (fx.values[2], fx.values[3]) = (num(d, "ClNs"), num(d, "Shrp"));
    fx
}

/// The two colors a filter was set up with.
fn inks(d: &Descriptor, fx: &mut Fx) {
    if !matches!(
        fx.kind,
        FxKind::Clouds | FxKind::DifferenceClouds | FxKind::Fibres
    ) {
        return;
    }
    for (key, from) in [("FrgC", 0), ("BckC", 3)] {
        if let Some(c) = inner(d, key).and_then(|c| parse_color(c).ok()) {
            let c = super::raw::setting::setting(&c);
            fx.values[from..from + 3].copy_from_slice(&c);
        }
    }
}

fn work(id: i32, d: &Descriptor, whole: &Descriptor) -> Option<SmartWork> {
    if let Some(f) = plain(id, d) {
        return Some(f.into());
    }
    if let Some(a) = adjustment(id, d) {
        return Some(a.into());
    }
    let mut fx = if id == 633 {
        reduce_noise(d)
    } else {
        let known = all().find(|k| k.id == id)?;
        let mut fx = Fx::new(known.kind);
        slots(known, d, &mut fx);
        rest(d, &mut fx);
        fx
    };
    inks(whole, &mut fx);
    Some(Filter::Fx(fx.clamped()).into())
}

/// All filters of a smart object. `Err` has the name of one that Photogon
/// does not have.
pub fn list(n: &mut Notes, fx: &Descriptor) -> Result<Vec<SmartFilter>, String> {
    let Some(V::List(all)) = fx.get("filterFXList") else {
        return Ok(Vec::new());
    };
    let empty = Descriptor::default();
    let mut out = Vec::new();
    for own in all {
        let V::Descriptor(d) = own else { continue };
        let id = number(d, "filterID").unwrap_or(0.0) as i32;
        let settings = inner(d, "Fltr").unwrap_or(&empty);
        let Some(work) = work(id, settings, d) else {
            return Err(match d.get("Nm  ") {
                Some(V::Text(t)) => t.trim_end_matches('\0').trim_end_matches('.').to_owned(),
                _ => "unknown".to_owned(),
            });
        };
        let blending = inner(d, "blendOptions");
        let mode = blending.and_then(|b| choice(b, "Md  "));
        let blend = mode.map(super::write::blend_named);
        if blend == Some(None) {
            n.add("A smart filter's blend mode is not known, so it is set to Normal");
        }
        out.push(SmartFilter {
            enabled: yes(d, "enab") != Some(false),
            opacity: blending
                .map_or(1.0, |b| num(b, "Opct") / 100.0)
                .clamp(0.0, 1.0),
            blend: blend.flatten().unwrap_or(BlendMode::Normal),
            ..SmartFilter::new(work)
        });
    }
    Ok(out)
}

/// The mask of the filters of the smart object called `place`: its rectangle
/// (top, left, bottom, right), how it is packed, and its data.
pub fn mask<'a>(block: &'a [u8], place: &str) -> Option<([i32; 4], u16, &'a [u8])> {
    let name: Vec<u8> = std::iter::once(place.len() as u8)
        .chain(place.bytes())
        .collect();
    let at = block.windows(name.len()).position(|w| w == name)?;
    let mut c = Cursor::new(&block[at + name.len()..]);
    c.u32()?;
    c.section(true)?;
    if c.u8()? == 0 {
        return None;
    }
    let rect = [c.i32()?, c.i32()?, c.i32()?, c.i32()?];
    let mut own = c.section(true)?;
    Some((rect, own.u16()?, own.rest()))
}
