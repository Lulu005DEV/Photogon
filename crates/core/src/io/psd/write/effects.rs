//! Layer styles as a PSD keeps them, with nothing left out.

use super::book::Book;
use super::color::color;
use super::desc::{Desc, Val};
use super::effects_bevel::bevel;
use super::fills::{contour, gradient, method, pattern, ramp};
use super::modes::choice;
use super::out::Out;
use crate::blend::BlendMode;
use crate::color::Rgba8;
use crate::doc::{
    Glow, GlowSource, GlowTechnique, LayerEffects, Light, Outline, Satin, Shadow, StrokeFill,
    StrokePosition,
};

/// The beginning of every effect.
fn start(class: &str, enabled: bool, blend: BlendMode) -> Desc {
    Desc::new(class)
        .with("enab", Val::Bool(enabled))
        .with("present", Val::Bool(true))
        .with("showInDialog", Val::Bool(true))
        .with("Md  ", choice(blend))
}

/// A color has no alpha in the file, so it is folded into the opacity.
pub(super) fn opacity(v: f32, c: Rgba8) -> Val {
    Val::percent(v * f32::from(c[3]) / 255.0 * 100.0)
}

fn shadow(s: &Shadow, light: Light, drop: bool) -> Desc {
    let angle = if s.global_light { light.angle } else { s.angle };
    start(if drop { "DrSh" } else { "IrSh" }, s.enabled, s.blend)
        .with("Clr ", color(s.color))
        .with("Opct", opacity(s.opacity, s.color))
        .with("uglg", Val::Bool(s.global_light))
        .with("lagl", Val::angle(angle))
        .with("Dstn", Val::px(s.distance))
        .with("Ckmt", Val::px(s.spread))
        .with("blur", Val::px(s.size))
        .with("Nose", Val::percent(s.noise))
        .with("AntA", Val::Bool(s.anti_alias))
        .with("TrnS", contour(&s.contour))
        .maybe("layerConceals", drop.then_some(Val::Bool(s.knocked_out)))
}

fn glow(g: &Glow, outer: bool) -> Desc {
    let d = start(if outer { "OrGl" } else { "IrGl" }, g.enabled, g.blend);
    let d = match &g.gradient {
        Some(own) => d
            .with("Grad", ramp(&own.ramp))
            .with("gs99", method(own.ramp.method)),
        None => d.with("Clr ", color(g.color)),
    };
    let technique = match g.technique {
        GlowTechnique::Softer => "SfBL",
        GlowTechnique::Precise => "PrBL",
    };
    let source = match g.source {
        GlowSource::Edge => "SrcE",
        GlowSource::Center => "SrcC",
    };
    let alpha = if g.gradient.is_some() {
        [255; 4]
    } else {
        g.color
    };
    d.with("Opct", opacity(g.opacity, alpha))
        .with("GlwT", Val::pick("BETE", technique))
        .with("Ckmt", Val::px(g.spread))
        .with("blur", Val::px(g.size))
        .with("Nose", Val::percent(g.noise))
        .with("ShdN", Val::percent(0.0))
        .with("AntA", Val::Bool(g.anti_alias))
        .with("TrnS", contour(&g.contour))
        .with("Inpr", Val::percent(g.range))
        .maybe("glwS", (!outer).then(|| Val::pick("IGSr", source)))
}

fn satin(s: &Satin) -> Desc {
    start("ChFX", s.enabled, s.blend)
        .with("Clr ", color(s.color))
        .with("AntA", Val::Bool(s.anti_alias))
        .with("Invr", Val::Bool(s.invert))
        .with("Opct", opacity(s.opacity, s.color))
        .with("lagl", Val::angle(s.angle))
        .with("Dstn", Val::px(s.distance))
        .with("blur", Val::px(s.size))
        .with("MpgS", contour(&s.contour))
}

fn stroke(s: &Outline, book: &mut Book) -> Desc {
    let style = match s.position {
        StrokePosition::Outside => "OutF",
        StrokePosition::Inside => "InsF",
        StrokePosition::Center => "CtrF",
    };
    let paint = match &s.fill {
        StrokeFill::Color => "SClr",
        StrokeFill::Gradient(_) => "GrFl",
        StrokeFill::Pattern(_) => "Ptrn",
    };
    let d = Desc::new("FrFX")
        .with("enab", Val::Bool(s.enabled))
        .with("present", Val::Bool(true))
        .with("showInDialog", Val::Bool(true))
        .with("Styl", Val::pick("FStl", style))
        .with("PntT", Val::pick("FrFl", paint))
        .with("Md  ", choice(s.blend))
        .with("Opct", opacity(s.opacity, s.color))
        .with("Sz  ", Val::px(s.size))
        .with("Clr ", color(s.color));
    let d = match &s.fill {
        StrokeFill::Color => d,
        StrokeFill::Gradient(g) => gradient(d, g, "gradientsInterpolationMethod"),
        StrokeFill::Pattern(p) => pattern(d, p, book, "Lnkd"),
    };
    d.with("overprint", Val::Bool(false))
}

/// One copy under its usual key, several as a list, as Photoshop has them.
fn copies(d: Desc, one: &str, many: &str, all: Vec<Desc>) -> Desc {
    match all.len() {
        0 => d,
        1 => match all.into_iter().next() {
            Some(only) => d.with(one, Val::Obj(only)),
            None => d,
        },
        _ => d.with(many, Val::list(all)),
    }
}

/// The block's key and what goes into it; nothing for a layer without a
/// style.
pub fn block(fx: &LayerEffects, light: Light, book: &mut Book) -> Option<([u8; 4], Vec<u8>)> {
    if fx.is_empty() {
        return None;
    }
    let drops: Vec<Desc> = fx
        .drop_shadow
        .iter()
        .map(|s| shadow(s, light, true))
        .collect();
    let inners: Vec<Desc> = fx
        .inner_shadow
        .iter()
        .map(|s| shadow(s, light, false))
        .collect();
    let solids: Vec<Desc> = fx
        .color_overlay
        .iter()
        .map(|o| {
            start("SoFi", o.enabled, o.blend)
                .with("Clr ", color(o.color))
                .with("Opct", opacity(o.opacity, o.color))
        })
        .collect();
    let ramps: Vec<Desc> = fx
        .gradient_overlay
        .iter()
        .map(|o| {
            let d = start("GrFl", o.enabled, o.blend).with("Opct", Val::percent(o.opacity * 100.0));
            gradient(d, &o.gradient, "gs99")
        })
        .collect();
    let lines: Vec<Desc> = fx.stroke.iter().map(|s| stroke(s, book)).collect();
    let several = [&drops, &inners, &solids, &ramps, &lines]
        .iter()
        .any(|l| l.len() > 1);
    let d = Desc::new("null")
        .with("Scl ", Val::percent(100.0))
        .with("masterFXSwitch", Val::Bool(!fx.hidden));
    let d = copies(d, "DrSh", "dropShadowMulti", drops);
    let d = copies(d, "IrSh", "innerShadowMulti", inners);
    let d = d.maybe(
        "OrGl",
        fx.outer_glow.as_ref().map(|g| Val::Obj(glow(g, true))),
    );
    let d = copies(d, "SoFi", "solidFillMulti", solids);
    let d = copies(d, "GrFl", "gradientFillMulti", ramps);
    let d = d.maybe(
        "patternFill",
        fx.pattern_overlay.as_ref().map(|o| {
            let own = start("patternFill", o.enabled, o.blend);
            let own = own.with("Opct", Val::percent(o.opacity * 100.0));
            Val::Obj(pattern(own, &o.pattern, book, "Algn"))
        }),
    );
    let d = copies(d, "FrFX", "frameFXMulti", lines);
    let d = d.maybe(
        "IrGl",
        fx.inner_glow.as_ref().map(|g| Val::Obj(glow(g, false))),
    );
    let d = d.maybe(
        "ebbl",
        fx.bevel.as_ref().map(|b| Val::Obj(bevel(b, light, book))),
    );
    let d = d.maybe("ChFX", fx.satin.as_ref().map(|s| Val::Obj(satin(s))));
    let mut out = Out::default();
    out.u32(0);
    out.put(&d.block());
    Some((if several { *b"lmfx" } else { *b"lfx2" }, out.bytes))
}
