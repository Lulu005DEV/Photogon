//! The settings in an `.xmp`, from Photogon or from another program.

use super::text::{attributes, plain, tag};
use super::{CURVES, seal};
use crate::develop::settings::{Crop, Develop};
use crate::develop::xmp_names::numbers;

pub(super) fn snapshots(text: &str) -> Vec<super::Snapshot> {
    let all = tag(text).map(|(from, to)| attributes(&text[from..to]));
    let own = all.unwrap_or_default();
    let own = own.iter().find(|a| a.0 == "photogon:Snapshots");
    own.and_then(|a| serde_json::from_str(&plain(a.1)).ok())
        .unwrap_or_default()
}

/// The settings in the text of an `.xmp`; `None` when it holds none.
pub fn read(text: &str) -> Option<Develop> {
    let (from, to) = tag(text)?;
    let all = attributes(&text[from..to]);
    let own = |n: &str| all.iter().find(|a| a.0 == n).map(|a| plain(a.1));
    let mut shared: Vec<(String, String)> = all
        .iter()
        .filter_map(|(n, v)| Some((n.strip_prefix("crs:")?.to_owned(), plain(v))))
        .collect();
    if own("photogon:Seal").is_some_and(|s| s == seal(&shared))
        && let Some(d) = own("photogon:Develop").and_then(|t| serde_json::from_str(&t).ok())
    {
        return Some(d);
    }
    // Some programs write elements instead of attributes.
    shared.extend(elements(&text[to..]));
    if shared.is_empty() {
        return None;
    }
    let value = |n: &str| shared.iter().find(|s| s.0 == n).map(|s| s.1.as_str());
    let number = |n: &str| {
        value(n)?
            .trim()
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite())
    };
    let mut d = Develop::raw();
    for (n, v) in numbers(&mut d) {
        if let Some(x) = number(&n) {
            *v = x;
        }
    }
    if value("WhiteBalance") != Some("As Shot")
        && let (Some(k), Some(t)) = (number("Temperature"), number("Tint"))
    {
        d.kelvin = Some([k, t]);
    }
    if value("HasCrop") == Some("True") {
        let edge = |n: &str, or: f32| number(&format!("Crop{n}")).unwrap_or(or).clamp(0.0, 1.0);
        d.crop = Some(Crop {
            edges: [
                edge("Left", 0.0),
                edge("Top", 0.0),
                edge("Right", 1.0),
                edge("Bottom", 1.0),
            ],
            angle: number("CropAngle").unwrap_or(0.0).clamp(-45.0, 45.0),
        });
    }
    for (name, points) in CURVES.iter().zip(&mut d.curve.points) {
        *points = list(text, name);
    }
    Some(d)
}

fn elements(text: &str) -> Vec<(String, String)> {
    text.split("<crs:")
        .skip(1)
        .filter_map(|part| {
            let (name, rest) = part.split_once('>')?;
            let value = &rest[..rest.find('<')?];
            let plain_one = !name.contains([' ', '/']) && !value.trim().is_empty();
            plain_one.then(|| (name.to_owned(), plain(value.trim())))
        })
        .collect()
}

fn list(text: &str, name: &str) -> Vec<(u8, u8)> {
    let part = || {
        let from = text.find(&format!("<crs:{name}>"))?;
        let to = text[from..].find(&format!("</crs:{name}>"))? + from;
        Some(&text[from..to])
    };
    let points: Vec<(u8, u8)> = part()
        .unwrap_or("")
        .split("<rdf:li>")
        .skip(1)
        .filter_map(|p| {
            let (x, y) = p.split('<').next()?.split_once(',')?;
            Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
        })
        .collect();
    if points[..] == [(0, 0), (255, 255)] {
        Vec::new()
    } else {
        points
    }
}
