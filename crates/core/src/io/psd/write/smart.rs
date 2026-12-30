//! Smart objects: where one lies and how it is bent. The files inside them
//! are in `inside.rs`.

use super::Block;
use super::desc::{Desc, Val};
use super::filters;
use super::out::Out;
use crate::doc::{Bend, SmartSpec, Source};
use crate::transform::Lattice;

/// The corners of a box, clockwise from the top left, two numbers each.
type Corners = [f64; 8];

/// Where the smart object lies, as Photoshop has it.
struct Placing {
    /// The corners of the picture as a parallelogram.
    corners: Corners,
    /// The same with perspective.
    bent: Corners,
    warp: Option<Lattice>,
}

fn through(m: [f64; 6], points: [[f64; 2]; 4]) -> Corners {
    let mut out = [0.0; 8];
    for (i, [x, y]) in points.into_iter().enumerate() {
        out[i * 2] = m[0] * x + m[2] * y + m[4];
        out[i * 2 + 1] = m[1] * x + m[3] * y + m[5];
    }
    out
}

/// `None` for a bend that Photoshop's smart objects do not have.
fn placing(spec: &SmartSpec, source: &Source, offset: (i32, i32)) -> Option<Placing> {
    let mut m = spec.transform;
    (m[4], m[5]) = (m[4] + f64::from(offset.0), m[5] + f64::from(offset.1));
    let (w, h) = (f64::from(source.w), f64::from(source.h));
    let own = [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]];
    let straight = through(m, own);
    match &spec.bend {
        None => Some(Placing {
            corners: straight,
            bent: straight,
            warp: None,
        }),
        Some(Bend::Corners(q)) => {
            let bent = through(m, *q);
            // Three of the corners make the parallelogram.
            let mut corners = bent;
            corners[4] = bent[2] + bent[6] - bent[0];
            corners[5] = bent[3] + bent[7] - bent[1];
            Some(Placing {
                corners,
                bent,
                warp: None,
            })
        }
        Some(Bend::Surface(l)) => Some(Placing {
            corners: straight,
            bent: straight,
            warp: Some(l.clone()),
        }),
        Some(Bend::Points { .. }) => None,
    }
}

fn bounds(source: &Source) -> Val {
    let px = |v: u32| Val::Unit(b"#Pxl", f64::from(v));
    let d = Desc::new("classFloatRect")
        .with("Top ", px(0))
        .with("Left", px(0))
        .with("Btom", px(source.h));
    Val::Obj(d.with("Rght", px(source.w)))
}

/// The settings every warp begins with.
fn warp_start(class: &str, style: &str, source: &Source) -> Desc {
    Desc::new(class)
        .with("warpStyle", Val::pick("warpStyle", style))
        .with("warpValue", Val::Num(0.0))
        .with("warpPerspective", Val::Num(0.0))
        .with("warpPerspectiveOther", Val::Num(0.0))
        .with("warpRotate", Val::pick("Ornt", "Hrzn"))
        .with("bounds", bounds(source))
        .with("uOrder", Val::Int(4))
        .with("vOrder", Val::Int(4))
}

fn mesh(l: &Lattice) -> Val {
    let row = |k: usize| l.points.iter().map(|p| p[k]).collect();
    Val::Points("rationalPoint", vec![("Hrzn", row(0)), ("Vrtc", row(1))])
}

fn split(l: &Lattice) -> bool {
    l.across.len() > 2 || l.down.len() > 2
}

fn plain_warp(warp: Option<&Lattice>, source: &Source) -> Desc {
    match warp.filter(|l| !split(l)) {
        Some(l) => warp_start("warp", "warpCustom", source).with(
            "customEnvelopeWarp",
            Val::Obj(Desc::new("customEnvelopeWarp").with("meshPoints", mesh(l))),
        ),
        None => warp_start("warp", "warpNone", source),
    }
}

/// A warp with split lines.
fn quilt(l: &Lattice, source: &Source) -> Desc {
    let cuts = |edges: &[f64], long: u32| edges.iter().map(|e| e * f64::from(long)).collect();
    let line = |key: &'static str, edges: &[f64], long: u32| {
        Val::Points("UntF", vec![(key, cuts(edges, long))])
    };
    let own = Desc::new("customEnvelopeWarp")
        .with("quiltSliceX", line("quiltSliceX", &l.across, source.w))
        .with("quiltSliceY", line("quiltSliceY", &l.down, source.h))
        .with("meshPoints", mesh(l));
    warp_start("quiltWarp", "warpCustom", source)
        .with("deformNumRows", Val::Int(l.high() as i32))
        .with("deformNumCols", Val::Int(l.wide() as i32))
        .with("customEnvelopeWarp", Val::Obj(own))
}

fn numbers(c: Corners) -> Val {
    Val::List(c.map(Val::Num).to_vec())
}

fn time(numerator: i32) -> Val {
    let d = Desc::new("null").with("numerator", Val::Int(numerator));
    Val::Obj(d.with("denominator", Val::Int(600)))
}

/// What identifies a smart object in the file.
pub struct Names {
    /// The file inside.
    pub file: String,
    /// This layer's use of it.
    pub place: String,
}

/// The blocks of a smart object. `Err` says what of it a PSD cannot hold.
pub fn blocks(
    spec: &SmartSpec,
    source: &Source,
    offset: (i32, i32),
    dpi: f32,
    names: &Names,
) -> Result<Vec<Block>, String> {
    if spec.frame.is_some() {
        return Err("A frame is saved as pixels".into());
    }
    let Some(place) = placing(spec, source, offset) else {
        return Err("A smart object bent by Puppet Warp is saved as pixels".into());
    };
    let fx = if spec.filters.is_empty() {
        None
    } else {
        let list = filters::list(&spec.filters, spec.filters_off, spec.filter_mask.off);
        let note = |name| {
            format!("The smart filter {name} has no place in a PSD; the layer is saved as pixels")
        };
        Some(list.map_err(note)?)
    };
    let warp = plain_warp(place.warp.as_ref(), source);
    let sheet = Desc::new("Pnt ")
        .with("Wdth", Val::Num(f64::from(source.w)))
        .with("Hght", Val::Num(f64::from(source.h)));
    let own = Desc::new("null")
        .with("Idnt", Val::text(&names.file))
        .with("placed", Val::text(&names.place))
        .with("PgNm", Val::Int(1))
        .with("totalPages", Val::Int(1))
        .with("frameStep", time(0))
        .with("duration", time(0))
        .with("frameCount", Val::Int(1))
        .with("Annt", Val::Int(16))
        .with("Type", Val::Int(2))
        .with("Trnf", numbers(place.corners))
        .with("nonAffineTransform", numbers(place.bent));
    let parts = place.warp.as_ref().filter(|l| split(l));
    let own = own
        .maybe("quiltWarp", parts.map(|l| Val::Obj(quilt(l, source))))
        .with("warp", Val::Obj(warp.clone()))
        .with("Sz  ", Val::Obj(sheet))
        .with("Rslt", Val::Unit(b"#Rsl", f64::from(dpi)))
        .maybe("filterFX", fx.map(Val::Obj));
    let mut new = Out::default();
    new.put(b"soLD");
    new.u32(4);
    new.put(&own.block());
    // The same for programs older than that.
    let mut old = Out::default();
    old.put(b"plcL");
    old.u32(3);
    old.pascal(&names.file, 1);
    [1, 1, 16, 2].into_iter().for_each(|v| old.u32(v));
    place.corners.into_iter().for_each(|v| old.f64(v));
    old.u32(0);
    old.put(&warp.block());
    Ok(vec![(*b"PlLd", old.bytes), (*b"SoLd", new.bytes)])
}
