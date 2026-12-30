//! The records of the filters that share one table of settings.

use super::super::filter_table::{How, known_as};
use super::desc::{Desc, Val};
use super::filters::{Record, whole};
use crate::filter::fx::{Fx, FxKind};

/// Settings of a kind that Photoshop has a place for but Photogon does not
/// change.
fn rest(fx: &Fx, d: Desc) -> Desc {
    let v = &fx.values;
    let tones = |a: f32, b: f32, radius: f32| {
        let own = Desc::new("adaptCorrectTones").with("Amnt", Val::percent(a));
        Val::Obj(
            own.with("Wdth", Val::percent(b))
                .with("Rds ", whole(radius)),
        )
    };
    let again = || Val::pick("UndA", "RptE");
    match fx.kind {
        FxKind::SmartBlur => d.with("SmBQ", Val::pick("SmBQ", "SBQH")),
        FxKind::Wave => d.with("UndA", again()),
        FxKind::LensFlare => {
            let (x, y) = (f64::from(v[1]) / 100.0, f64::from(v[2]) / 100.0);
            d.with("FlrC", Val::point("Pnt ", x, y))
        }
        FxKind::Extrude => d
            .with("ExtF", Val::Bool(false))
            .with("ExtM", Val::Bool(false))
            .with("ExtT", Val::pick("ExtT", "Blks"))
            .with("ExtR", Val::pick("ExtR", "Rndm"))
            .with("FlRs", Val::Int(1)),
        FxKind::Maximum | FxKind::Minimum => {
            let kind = if v[1] >= 0.5 {
                "squareness"
            } else {
                "roundness"
            };
            d.with("preserveShape", Val::pick("preserveShape", kind))
        }
        FxKind::Custom => d.with(
            "Mtrx",
            Val::List(v[..25].iter().map(|v| whole(*v)).collect()),
        ),
        FxKind::SmartSharpen => d
            .with("Thsh", Val::Int(0))
            .with("moreAccurate", Val::Bool(false))
            .with("preset", Val::text("Default"))
            .with("sdwM", tones(v[5], 50.0, 1.0))
            .with("hglM", tones(v[6], 50.0, 1.0)),
        FxKind::ShadowsHighlights => d
            .with("sdwM", tones(v[0], v[2], v[3]))
            .with("hglM", tones(v[1], v[4], v[5])),
        _ => d,
    }
}

pub(super) fn table(fx: &Fx) -> Option<Record> {
    if fx.kind == FxKind::ReduceNoise {
        return Some(reduce_noise(fx));
    }
    let known = known_as(fx.kind)?;
    if known.class.is_empty() {
        return Some((known.name, known.id, None));
    }
    let start = Desc::named(known.class, known.name);
    let d = known.slots.iter().fold(start, |d, s| {
        let v = fx.values[s.at];
        d.with(
            s.key,
            match s.how {
                How::Whole => whole(v),
                How::Number => Val::Num(f64::from(v)),
                How::Pixels => Val::px(v),
                How::Percent => Val::percent(v),
                How::Pick(kind, names) => {
                    let last = names.len() - 1;
                    Val::pick(kind, names[(v.max(0.0) as usize).min(last)])
                }
            },
        )
    });
    Some((known.name, known.id, Some(rest(fx, d))))
}

fn reduce_noise(fx: &Fx) -> Record {
    let v = &fx.values;
    let channels = ["Cmps", "Rd  ", "Grn ", "Bl  "].map(|name| {
        let d = Desc::new("channelDenoiseParams").with("Chnl", Val::List(vec![Val::Channel(name)]));
        if name == "Cmps" {
            d.with("Amnt", whole(v[0])).with("EdgF", whole(v[1]))
        } else {
            d.with("Amnt", Val::Int(0))
        }
    });
    let d = Desc::named("denoise", "Reduce Noise")
        .with("ClNs", Val::percent(v[2]))
        .with("Shrp", Val::percent(v[3]))
        .with("removeJPEGArtifact", Val::Bool(false))
        .with("channelDenoise", Val::list(channels))
        .with("preset", Val::text("Default"));
    ("Reduce Noise", 633, Some(d))
}
