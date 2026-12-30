//! Colors, gradients, patterns and contours as settings records.

use super::book::Book;
use super::color::color;
use super::desc::{Desc, Val};
use crate::color::Rgba8;
use crate::doc::Contour;
use crate::fill::{ColorRamp, Fill, GradientFill, Method, Noise, NoiseModel, PatternFill};
use crate::paint::gradient::GradientShape;

/// Photoshop counts places on a gradient, and its smoothness, up to this.
const FULL: f32 = 4096.0;

fn place(v: f32) -> Val {
    Val::Int((v.clamp(0.0, 1.0) * FULL).round() as i32)
}

/// The file keeps a middle with the stop after it, Photogon with the one
/// before.
fn middle(mids: &[f32], i: usize) -> Val {
    let own = i.checked_sub(1).and_then(|i| mids.get(i));
    Val::Int((own.map_or(0.5, |m| *m) * 100.0).round() as i32)
}

pub fn method(m: Method) -> Val {
    let name = match m {
        Method::Classic => "Gcls",
        Method::Perceptual => "Perc",
        Method::Linear => "Lnr ",
        Method::Smooth => "Smoo",
    };
    Val::pick("gradientInterpolationMethodType", name)
}

/// A rolled gradient: only what it is rolled with.
fn rolled(n: &Noise) -> Val {
    let model = match n.model {
        NoiseModel::Rgb => "RGBC",
        NoiseModel::Hsb => "HSBl",
        NoiseModel::Lab => "LbCl",
    };
    let limits = |v: [f32; 4]| {
        let whole = |v: f32| Val::Int((v.clamp(0.0, 1.0) * 100.0).round() as i32);
        Val::List(v.into_iter().map(whole).collect())
    };
    Val::Obj(
        Desc::named("Grdn", "Gradient")
            .with("Nm  ", Val::text("Custom"))
            .with("GrdF", Val::pick("GrdF", "ClNs"))
            .with("ShTr", Val::Bool(n.transparency))
            .with("VctC", Val::Bool(n.restrict))
            .with("ClrS", Val::pick("ClrS", model))
            .with("RndS", Val::Int(n.seed as i32))
            .with("Smth", place(n.roughness / 100.0))
            .with("Mnm ", limits(n.min))
            .with("Mxm ", limits(n.max)),
    )
}

pub fn ramp(ramp: &ColorRamp) -> Val {
    if let Some(noise) = &ramp.noise {
        return rolled(noise);
    }
    let mids: Vec<f32> = ramp.stops.iter().map(|s| s.mid).collect();
    let colors = ramp.stops.iter().enumerate().map(|(i, s)| {
        Desc::new("Clrt")
            .with("Clr ", color(s.color))
            .with("Type", Val::pick("Clry", "UsrS"))
            .with("Lctn", place(s.pos))
            .with("Mdpn", middle(&mids, i))
    });
    let clear = ramp.opacity_stops();
    let mids: Vec<f32> = clear.iter().map(|c| c.mid).collect();
    let opacities = clear.iter().enumerate().map(|(i, c)| {
        Desc::new("TrnS")
            .with("Opct", Val::percent(c.opacity * 100.0))
            .with("Lctn", place(c.pos))
            .with("Mdpn", middle(&mids, i))
    });
    let smooth = (ramp.smooth / 100.0 * FULL).round();
    Val::Obj(
        Desc::named("Grdn", "Gradient")
            .with("Nm  ", Val::text("Custom"))
            .with("GrdF", Val::pick("GrdF", "CstS"))
            .with("Intr", Val::Num(f64::from(smooth)))
            .with("Clrs", Val::list(colors))
            .with("Trns", Val::list(opacities)),
    )
}

pub fn shape(s: GradientShape) -> Val {
    let name = match s {
        GradientShape::Linear => "Lnr ",
        GradientShape::Radial => "Rdl ",
        GradientShape::Angle => "Angl",
        GradientShape::Reflected => "Rflc",
        GradientShape::Diamond => "Dmnd",
    };
    Val::pick("GrdT", name)
}

/// A gradient and how it lies, added to `d`. `key` is the name its method
/// goes by there.
pub fn gradient(d: Desc, g: &GradientFill, key: &str) -> Desc {
    let at = Desc::new("Pnt ")
        .with("Hrzn", Val::percent(g.offset.0))
        .with("Vrtc", Val::percent(g.offset.1));
    d.with("Grad", ramp(&g.ramp))
        .with(key, method(g.ramp.method))
        .with("Angl", Val::angle(g.angle))
        .with("Type", shape(g.shape))
        .with("Rvrs", Val::Bool(g.reverse))
        .with("Dthr", Val::Bool(g.dither))
        .with("Algn", Val::Bool(true))
        .with("Scl ", Val::percent(g.scale))
        .with("Ofst", Val::Obj(at))
}

/// A pattern and how it lies, added to `d`. `linked` is the key that tells
/// whether it goes along with the layer.
pub fn pattern(d: Desc, p: &PatternFill, book: &mut Book, linked: &str) -> Desc {
    let (name, id) = book.name(p);
    let which = Desc::new("Ptrn")
        .with("Nm  ", Val::Text(name))
        .with("Idnt", Val::Text(id));
    let (x, y) = p.phase;
    d.with("Ptrn", Val::Obj(which))
        .with("Angl", Val::angle(p.angle))
        .with("Scl ", Val::percent(p.scale))
        .with(linked, Val::Bool(!p.unlinked))
        .with("phase", Val::point("Pnt ", f64::from(x), f64::from(y)))
}

pub fn solid(c: Rgba8) -> Desc {
    Desc::new("null").with("Clr ", color(c))
}

/// What a fill layer or a shape is painted with, and the key of the block it
/// goes into.
pub fn content(fill: &Fill, book: &mut Book) -> (&'static [u8; 4], Desc) {
    match fill {
        Fill::Solid(c) => (b"SoCo", solid(*c)),
        Fill::Gradient(g) => {
            let key = "gradientsInterpolationMethod";
            (b"GdFl", gradient(Desc::new("null"), g, key))
        }
        Fill::Pattern(p) => (b"PtFl", pattern(Desc::new("null"), p, book, "Algn")),
    }
}

pub fn contour(c: &Contour) -> Val {
    let name = c
        .preset_index()
        .map_or("Custom", |i| crate::doc::CONTOUR_PRESETS[i]);
    let points = c.points.iter().enumerate().map(|(i, &(x, y))| {
        Desc::new("CrPt")
            .with("Hrzn", Val::Num(f64::from(x) * 255.0))
            .with("Vrtc", Val::Num(f64::from(y) * 255.0))
            .with("Cnty", Val::Bool(c.is_smooth(i)))
    });
    let d = Desc::new("ShpC").with("Nm  ", Val::text(name));
    Val::Obj(d.with("Crv ", Val::list(points)))
}
