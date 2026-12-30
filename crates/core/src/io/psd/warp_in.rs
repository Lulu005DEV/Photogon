//! The warp of a smart object: a surface of points, with split lines or
//! without.

use ag_psd::descriptor::{Descriptor, DescriptorValue as V};

use super::settings::{choice, inner, number};
use crate::transform::Lattice;

/// A row of numbers out of a list of points.
fn row<'a>(d: &'a Descriptor, list: &str, key: &str) -> &'a [f64] {
    let Some(V::ObjectArray(rows)) = d.get(list) else {
        return &[];
    };
    let found = rows.iter().find(|r| r.type_ == key);
    found.map_or(&[], |r| r.values.as_slice())
}

fn points(own: &Descriptor) -> Vec<[f64; 2]> {
    let (x, y) = (
        row(own, "meshPoints", "Hrzn"),
        row(own, "meshPoints", "Vrtc"),
    );
    x.iter().zip(y).map(|(x, y)| [*x, *y]).collect()
}

/// Cut lines as parts of `long`, from 0 to 1.
fn cuts(own: &Descriptor, key: &str, long: f64) -> Vec<f64> {
    let mut all: Vec<f64> = row(own, key, key)
        .iter()
        .map(|v| (v / long).clamp(0.0, 1.0))
        .collect();
    if let [first, .., last] = &mut all[..] {
        (*first, *last) = (0.0, 1.0);
    }
    all
}

/// How a smart object of `size` is warped.
pub enum Warp {
    None,
    Surface(Lattice),
    /// One of the named shapes, which Photogon draws in another way.
    Named,
}

/// Whether every point lies where it would without a warp.
fn resting(l: &Lattice, size: (f64, f64)) -> bool {
    let (wide, high) = (l.wide(), l.high());
    let place = |edges: &[f64], i: usize| {
        let (k, r) = (i / 3, i % 3);
        let from = edges[k.min(edges.len() - 1)];
        let to = edges.get(k + 1).copied().unwrap_or(from);
        from + (to - from) * r as f64 / 3.0
    };
    l.points.iter().enumerate().all(|(i, p)| {
        let (x, y) = (place(&l.across, i % wide), place(&l.down, i / wide));
        (p[0] - x * size.0).abs() < 0.5 && (p[1] - y * size.1).abs() < 0.5
    }) && l.points.len() == wide * high
}

fn surface(own: &Descriptor, across: Vec<f64>, down: Vec<f64>, size: (f64, f64)) -> Option<Warp> {
    let lattice = Lattice {
        across,
        down,
        points: points(own),
    };
    if lattice.points.len() != lattice.wide() * lattice.high() {
        return None;
    }
    Some(if resting(&lattice, size) {
        Warp::None
    } else {
        Warp::Surface(lattice)
    })
}

/// Reads the warp in a smart object's settings. `size` is that of the
/// picture inside.
pub fn warp(d: &Descriptor, size: (f64, f64)) -> Warp {
    if let Some(quilt) = inner(d, "quiltWarp")
        && let Some(own) = inner(quilt, "customEnvelopeWarp")
    {
        let across = cuts(own, "quiltSliceX", size.0);
        let down = cuts(own, "quiltSliceY", size.1);
        if across.len() > 1 && down.len() > 1 {
            return surface(own, across, down, size).unwrap_or(Warp::Named);
        }
    }
    let Some(plain) = inner(d, "warp") else {
        return Warp::None;
    };
    match choice(plain, "warpStyle") {
        None | Some("warpNone") => Warp::None,
        Some("warpCustom") => match inner(plain, "customEnvelopeWarp") {
            Some(own) => {
                let whole = || vec![0.0, 1.0];
                surface(own, whole(), whole(), size).unwrap_or(Warp::Named)
            }
            None => Warp::None,
        },
        Some(_) => {
            let still = |key| number(plain, key).unwrap_or(0.0) == 0.0;
            if still("warpValue") && still("warpPerspective") && still("warpPerspectiveOther") {
                Warp::None
            } else {
                Warp::Named
            }
        }
    }
}
