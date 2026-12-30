//! Picking values out of the settings ("descriptors") a PSD keeps for effects,
//! for the ones `ag-psd` does not hand on.

use ag_psd::descriptor::{
    Descriptor, DescriptorValue as V, parse_color, read_version_and_descriptor,
};
use ag_psd::psd::{ColorStop, GradientColorModel, OpacityStop};
use ag_psd::reader::PsdReader;

use super::fx::Notes;
use super::gradient::{Rolled, method_named, ramp_of};
use super::patterns_in::Patterns;
use crate::doc::Contour;
use crate::fill::{GradientFill, PatternFill, PatternRef};

/// The settings in a layer-effects block, which begins with a version number.
pub fn effects(block: &[u8]) -> Option<Descriptor> {
    let mut reader = PsdReader::new(block.get(4..)?, None, None);
    read_version_and_descriptor(&mut reader).ok()
}

/// The settings in a block that is nothing else.
pub fn versioned(block: &[u8]) -> Option<Descriptor> {
    let mut reader = PsdReader::new(block, None, None);
    read_version_and_descriptor(&mut reader).ok()
}

/// How many bytes the settings at the start of `block` take, with their
/// version number.
pub fn versioned_long(block: &[u8]) -> Option<usize> {
    let mut reader = PsdReader::new(block, None, None);
    read_version_and_descriptor(&mut reader).ok()?;
    Some(reader.offset)
}

/// A list of plain numbers.
pub fn numbers(d: &Descriptor, key: &str) -> Vec<f32> {
    let all = match d.get(key) {
        Some(V::List(all)) => all.as_slice(),
        _ => &[],
    };
    let one = |v: &V| match v {
        V::Integer(v) => Some(*v as f32),
        V::Double(v) => Some(*v as f32),
        V::UnitDouble(v) => Some(v.value as f32),
        _ => None,
    };
    all.iter().filter_map(one).collect()
}

pub fn number(d: &Descriptor, key: &str) -> Option<f64> {
    match d.get(key)? {
        V::Integer(v) => Some(f64::from(*v)),
        V::Double(v) => Some(*v),
        V::UnitDouble(v) => Some(v.value),
        _ => None,
    }
}

pub fn yes(d: &Descriptor, key: &str) -> Option<bool> {
    match d.get(key)? {
        V::Boolean(v) => Some(*v),
        _ => None,
    }
}

pub fn choice<'a>(d: &'a Descriptor, key: &str) -> Option<&'a str> {
    match d.get(key)? {
        V::Enum(v) => v.rsplit('.').next(),
        _ => None,
    }
}

/// Written words, without the zero at their end.
pub fn text(d: &Descriptor, key: &str) -> Option<String> {
    match d.get(key)? {
        V::Text(v) => Some(v.trim_end_matches('\0').to_owned()),
        _ => None,
    }
}

pub fn inner<'a>(d: &'a Descriptor, key: &str) -> Option<&'a Descriptor> {
    match d.get(key)? {
        V::Descriptor(v) => Some(v),
        _ => None,
    }
}

/// The copies of an effect: a list under `many`, or a single one under `one`.
pub fn copies<'a>(d: &'a Descriptor, many: &str, one: &str) -> Vec<&'a Descriptor> {
    match d.get(many) {
        Some(V::List(all)) => all
            .iter()
            .filter_map(|v| match v {
                V::Descriptor(d) => Some(d),
                _ => None,
            })
            .collect(),
        _ => inner(d, one).into_iter().collect(),
    }
}

fn list<'a>(d: &'a Descriptor, key: &str) -> impl Iterator<Item = &'a Descriptor> {
    let all = match d.get(key) {
        Some(V::List(all)) => all.as_slice(),
        _ => &[],
    };
    all.iter().filter_map(|v| match v {
        V::Descriptor(d) => Some(d),
        _ => None,
    })
}

pub fn contour(d: &Descriptor, key: &str) -> Option<Contour> {
    let points: Vec<((f32, f32), bool)> = list(inner(d, key)?, "Crv ")
        .filter_map(|p| {
            let at = |k| number(p, k).map(|v| (v / 255.0).clamp(0.0, 1.0) as f32);
            // A point is only a corner when it is said to be.
            Some((at("Hrzn").zip(at("Vrtc"))?, yes(p, "Cnty") != Some(false)))
        })
        .collect();
    let (points, smooth): (Vec<_>, Vec<_>) = points.into_iter().unzip();
    let corners = Contour::lines(points.clone());
    if points.len() < 2 || corners.preset_index().is_some() {
        // Photogon wrote its own ones without saying that they have corners.
        return (points.len() >= 2).then_some(corners);
    }
    Some(Contour { points, smooth })
}

/// The colours of a glow, when they are a gradient.
pub fn gradient(n: &mut Notes, d: &Descriptor) -> Option<GradientFill> {
    let g = inner(d, "Grad")?;
    let place = |s: &Descriptor| number(s, "Lctn").unwrap_or(0.0) / 4096.0;
    let middle = |s: &Descriptor| number(s, "Mdpn").unwrap_or(50.0) / 100.0;
    let colors: Vec<ColorStop> = list(g, "Clrs")
        .filter_map(|s| {
            Some(ColorStop {
                color: parse_color(inner(s, "Clr ")?).ok()?,
                location: place(s),
                midpoint: middle(s),
            })
        })
        .collect();
    let opacities: Vec<OpacityStop> = list(g, "Trns")
        .map(|s| OpacityStop {
            opacity: number(s, "Opct").unwrap_or(100.0) / 100.0,
            location: place(s),
            midpoint: middle(s),
        })
        .collect();
    let ramp = if colors.is_empty() {
        let share = |key| -> Vec<f64> {
            let all = numbers(g, key).into_iter();
            all.map(|v| f64::from(v) / 100.0).collect()
        };
        Rolled {
            seed: number(g, "RndS"),
            roughness: number(g, "Smth").map(|v| v / 4096.0),
            model: choice(g, "ClrS").map(|c| match c {
                "HSBl" => GradientColorModel::Hsb,
                "LbCl" => GradientColorModel::Lab,
                _ => GradientColorModel::Rgb,
            }),
            restrict: yes(g, "VctC"),
            transparency: yes(g, "ShTr"),
            min: &share("Mnm "),
            max: &share("Mxm "),
        }
        .ramp(n)
    } else {
        let smoothness = number(g, "Intr").map(|v| v / 4096.0);
        let method = choice(d, "gs99").or_else(|| choice(d, "gradientsInterpolationMethod"));
        let method = method.and_then(method_named);
        ramp_of(n, &colors, &opacities, smoothness, method)
    };
    Some(GradientFill {
        ramp,
        ..GradientFill::default()
    })
}

/// The pattern an effect uses, with its size, angle and place. `linked` is
/// the key that tells whether it goes along with the layer.
pub fn pattern(
    n: &mut Notes,
    patterns: &Patterns,
    d: &Descriptor,
    linked: &str,
) -> Option<PatternFill> {
    let id = match inner(d, "Ptrn")?.get("Idnt") {
        Some(V::Text(id)) => id.trim_end_matches('\0'),
        _ => return None,
    };
    let Some(&tile) = patterns.get(id) else {
        n.add("A pattern is missing from the file, so another one stands in");
        return Some(PatternFill::default());
    };
    let phase = inner(d, "phase").map_or((0, 0), |p| {
        let at = |k| number(p, k).unwrap_or(0.0).round() as i32;
        (at("Hrzn"), at("Vrtc"))
    });
    Some(PatternFill {
        pattern: PatternRef::Doc(tile),
        scale: number(d, "Scl ").unwrap_or(100.0) as f32,
        phase,
        angle: number(d, "Angl").unwrap_or(0.0) as f32,
        unlinked: yes(d, linked) == Some(false),
    })
}
