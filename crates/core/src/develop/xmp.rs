//! Settings beside a raw file, in an `.xmp` of the same name. What means the
//! same in Adobe's programs is written under their published names; the
//! whole of it in one property of Photogon's own. An `.xmp` that is there
//! already keeps everything else it holds.

mod read;
mod text;

use std::path::{Path, PathBuf};

use super::settings::{Crop, Develop};
use super::xmp_names::numbers;
use text::{attributes, escaped, tag};

pub use read::read;

use crate::io::{IoError, write_atomic};

/// Settings kept by name.
pub type Snapshot = (String, Develop);

const EMPTY: &str = "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n  <rdf:Description rdf:about=\"\">\n  </rdf:Description>\n </rdf:RDF>\n</x:xmpmeta>\n";
const CRS: &str = "http://ns.adobe.com/camera-raw-settings/1.0/";
const OWN: &str = "urn:photogon:develop:1";
const CURVES: [&str; 4] = [
    "ToneCurvePV2012",
    "ToneCurvePV2012Red",
    "ToneCurvePV2012Green",
    "ToneCurvePV2012Blue",
];

pub fn path_beside(raw: &Path) -> PathBuf {
    raw.with_extension("xmp")
}

/// The settings kept beside a raw file, if there are any.
pub fn beside(raw: &Path) -> Option<Develop> {
    read(&std::fs::read_to_string(path_beside(raw)).ok()?)
}

/// The snapshots kept there, by name.
pub fn snapshots_beside(raw: &Path) -> Vec<Snapshot> {
    let text = std::fs::read_to_string(path_beside(raw)).unwrap_or_default();
    read::snapshots(&text)
}

pub fn save_beside(raw: &Path, d: &Develop, snapshots: &[Snapshot]) -> Result<(), IoError> {
    let path = path_beside(raw);
    let old = std::fs::read_to_string(&path).unwrap_or_default();
    write_atomic(&path, write(&old, d, snapshots).as_bytes())
}

/// Adobe's names and values for these settings.
fn shared(d: &Develop) -> Vec<(String, String)> {
    let mut copy = d.clone();
    let number = |n: &str, v: f32| {
        if n.contains("Exposure") || n.contains("Radius") {
            format!("{v:+.2}")
        } else {
            format!("{}", (v * 100.0).round() / 100.0)
        }
    };
    let mut out: Vec<(String, String)> = numbers(&mut copy)
        .into_iter()
        .map(|(n, v)| {
            let text = number(&n, *v);
            (n, text)
        })
        .collect();
    let mut put = |n: &str, v: String| out.push((n.into(), v));
    put("ProcessVersion", "15.4".into());
    put("HasSettings", "True".into());
    if let Some([k, t]) = d.kelvin {
        put("WhiteBalance", "Custom".into());
        put("Temperature", format!("{k:.0}"));
        put("Tint", format!("{t:+.0}"));
    } else {
        put("WhiteBalance", "As Shot".into());
    }
    let crop = d.crop.unwrap_or(Crop {
        edges: [0.0, 0.0, 1.0, 1.0],
        angle: 0.0,
    });
    for (n, v) in ["Left", "Top", "Right", "Bottom"].iter().zip(crop.edges) {
        put(&format!("Crop{n}"), format!("{v:.6}"));
    }
    put("CropAngle", format!("{:.2}", crop.angle));
    put(
        "HasCrop",
        if d.crop.is_some() { "True" } else { "False" }.into(),
    );
    out
}

/// A number for a list of names and values, to see whether another program
/// changed them.
fn seal(list: &[(String, String)]) -> String {
    let mut all: Vec<String> = list.iter().map(|(n, v)| format!("{n}={v}")).collect();
    all.sort();
    let hash = all
        .join(";")
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        });
    format!("{hash:016x}")
}

fn curve(points: &[(u8, u8)], name: &str) -> String {
    let straight = [(0, 0), (255, 255)];
    let points = if points.len() < 2 {
        &straight[..]
    } else {
        points
    };
    let list: String = points
        .iter()
        .map(|(x, y)| format!("     <rdf:li>{x}, {y}</rdf:li>\n"))
        .collect();
    format!("   <crs:{name}>\n    <rdf:Seq>\n{list}    </rdf:Seq>\n   </crs:{name}>\n")
}

/// Puts the settings into the text of an `.xmp`.
pub fn write(old: &str, d: &Develop, snapshots: &[Snapshot]) -> String {
    let text = if tag(old).is_some() { old } else { EMPTY };
    let Some((from, to)) = tag(text) else {
        return text.to_owned();
    };
    let own = &text[from..to];
    let closed = own.ends_with("/>");
    let shared = shared(d);
    let mut head = String::from("<rdf:Description");
    let ours = |n: &str| {
        n.starts_with("photogon:")
            || matches!(n, "xmlns:crs" | "xmlns:photogon")
            || n.strip_prefix("crs:").is_some_and(|n| {
                matches!(n, "Temperature" | "Tint") || shared.iter().any(|s| s.0 == n)
            })
    };
    for (n, v) in attributes(own).iter().filter(|a| !ours(a.0)) {
        head += &format!("\n    {n}=\"{v}\"");
    }
    head += &format!("\n    xmlns:crs=\"{CRS}\"\n    xmlns:photogon=\"{OWN}\"");
    for (n, v) in &shared {
        head += &format!("\n    crs:{n}=\"{}\"", escaped(v));
    }
    let all = serde_json::to_string(d).unwrap_or_default();
    head += &format!("\n    photogon:Seal=\"{}\"", seal(&shared));
    if !snapshots.is_empty() {
        let all = serde_json::to_string(snapshots).unwrap_or_default();
        head += &format!("\n    photogon:Snapshots=\"{}\"", escaped(&all));
    }
    head += &format!("\n    photogon:Develop=\"{}\">\n", escaped(&all));
    let curves = CURVES.iter().zip(&d.curve.points);
    head.extend(curves.map(|(n, p)| curve(p, n)));
    let mut rest = text[to..].to_owned();
    for name in CURVES {
        let (open, shut) = (format!("<crs:{name}>"), format!("</crs:{name}>"));
        while let (Some(a), Some(b)) = (rest.find(&open), rest.find(&shut)) {
            if b < a {
                break;
            }
            rest.replace_range(a..b + shut.len(), "");
        }
    }
    let end = if closed { "  </rdf:Description>" } else { "" };
    format!("{}{head}{end}{rest}", &text[..from])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::develop::knobs;

    fn some() -> Develop {
        let mut d = Develop::raw();
        d.knobs.0[knobs::EXPOSURE] = 0.75;
        d.knobs.0[knobs::SHADOWS] = 40.0;
        d.kelvin = Some([4800.0, 12.0]);
        d.mixer[5][1] = -30.0;
        d.curve.points[0] = vec![(0, 10), (128, 140), (255, 250)];
        d
    }

    #[test]
    fn what_is_written_is_read() {
        let d = some();
        let kept = vec![("Second try".to_owned(), Develop::raw())];
        let text = write("", &d, &kept);
        assert_eq!(read::snapshots(&text), kept);
        assert!(text.contains("crs:Exposure2012=\"+0.75\""), "{text}");
        assert!(text.contains("crs:SaturationAdjustmentBlue=\"-30\""));
        assert_eq!(read(&text), Some(d));
    }

    #[test]
    fn a_change_by_another_program_counts() {
        let text =
            write("", &some(), &[]).replace("crs:Shadows2012=\"40\"", "crs:Shadows2012=\"-25\"");
        let d = read(&text).unwrap_or_default();
        assert_eq!(d.knobs.0[knobs::SHADOWS], -25.0);
        assert_eq!(d.knobs.0[knobs::EXPOSURE], 0.75);
        assert_eq!(d.kelvin, Some([4800.0, 12.0]));
        assert_eq!(d.curve.points[0], vec![(0, 10), (128, 140), (255, 250)]);
    }

    #[test]
    fn other_things_in_the_file_stay() {
        let old = EMPTY.replace(
            "rdf:about=\"\"",
            "rdf:about=\"\" xmp:Rating=\"4\" crs:Contrast2012=\"9\"",
        );
        let twice = write(&write(&old, &some(), &[]), &Develop::raw(), &[]);
        assert!(twice.contains("xmp:Rating=\"4\""));
        assert_eq!(twice.matches("crs:Contrast2012").count(), 1);
        assert_eq!(twice.matches("<crs:ToneCurvePV2012>").count(), 1);
        assert_eq!(read(&twice), Some(Develop::raw()));
    }
}
