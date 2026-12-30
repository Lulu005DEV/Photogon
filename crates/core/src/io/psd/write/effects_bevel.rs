//! Bevel & Emboss as a PSD keeps it, texture included.

use super::book::Book;
use super::color::color;
use super::desc::{Desc, Val};
use super::effects::opacity;
use super::fills::{contour, pattern};
use super::modes::choice;
use crate::doc::{Bevel, BevelStyle, BevelTechnique, Light};

pub(super) fn bevel(b: &Bevel, light: Light, book: &mut Book) -> Desc {
    let (angle, altitude) = if b.global_light {
        (light.angle, light.altitude)
    } else {
        (b.angle, b.altitude)
    };
    let technique = match b.technique {
        BevelTechnique::Smooth => "SfBL",
        BevelTechnique::ChiselHard => "PrBL",
        BevelTechnique::ChiselSoft => "Slmt",
    };
    let style = match b.style {
        BevelStyle::Outer => "OtrB",
        BevelStyle::Inner => "InrB",
        BevelStyle::Emboss => "Embs",
        BevelStyle::Pillow => "PlEb",
        BevelStyle::Stroke => "strokeEmboss",
    };
    let texture = b.texture.as_ref().filter(|t| t.enabled);
    let d = Desc::new("ebbl")
        .with("enab", Val::Bool(b.enabled))
        .with("present", Val::Bool(true))
        .with("showInDialog", Val::Bool(true))
        .with("hglM", choice(b.highlight_blend))
        .with("hglC", color(b.highlight_color))
        .with("hglO", opacity(b.highlight_opacity, b.highlight_color))
        .with("sdwM", choice(b.shadow_blend))
        .with("sdwC", color(b.shadow_color))
        .with("sdwO", opacity(b.shadow_opacity, b.shadow_color))
        .with("bvlT", Val::pick("bvlT", technique))
        .with("bvlS", Val::pick("BESl", style))
        .with("uglg", Val::Bool(b.global_light))
        .with("lagl", Val::angle(angle))
        .with("Lald", Val::angle(altitude))
        .with("srgR", Val::percent(b.depth))
        .with("blur", Val::px(b.size))
        .with(
            "bvlD",
            Val::pick("BESs", if b.up { "In  " } else { "Out " }),
        )
        .with("TrnS", contour(&b.gloss))
        .with("antialiasGloss", Val::Bool(b.gloss_anti_alias))
        .with("Sftn", Val::px(b.soften))
        .with("useShape", Val::Bool(b.contour_on))
        .with("MpgS", contour(&b.contour))
        .with("AntA", Val::Bool(b.contour_anti_alias))
        .with("Inpr", Val::percent(b.contour_range))
        .with("useTexture", Val::Bool(texture.is_some()));
    match texture {
        Some(t) => pattern(d, &t.pattern, book, "Algn")
            .with("textureDepth", Val::percent(t.depth))
            .with("InvT", Val::Bool(t.invert)),
        None => d,
    }
}
