//! Style files. Each style is the settings of a layer's effects, as a PSD has
//! them, so a small PSD with one layer for each is made and opened.

use super::Style;
use super::gradients::plain;
use crate::fill::Pattern;
use crate::io::psd::presets::{Cursor, Out, text, versioned, versioned_long};

pub fn read(bytes: &[u8]) -> Result<Vec<Style>, String> {
    let mut c = Cursor::new(bytes);
    if c.u16() != Some(2) || c.tag() != Some(*b"8BSL") {
        return Err("That is no style file.".into());
    }
    let damaged = || "The style file is damaged.".to_owned();
    let _version = c.u16();
    let length = c.u32().ok_or_else(damaged)? as usize;
    let patterns = c.take(length).ok_or_else(damaged)?;
    let count = c.u32().ok_or_else(damaged)?;
    let mut found = Vec::new();
    for _ in 0..count.min(100_000) {
        let Some(own) = c.u32().and_then(|n| c.take((n as usize).min(c.left()))) else {
            break;
        };
        found.extend(style(own));
    }
    let file = psd(&found, patterns);
    let doc = crate::io::psd::from_bytes(&file)
        .map_err(|e| format!("The style file could not be read: {e}"))?
        .doc;
    let made = doc.root().iter().filter_map(|&id| doc.layer(id));
    let named = made.zip(&found).map(|(layer, (name, _))| {
        let effects = layer.props.effects.clone();
        Style {
            name: name.clone(),
            patterns: used(&effects, &doc.extras.patterns),
            effects,
        }
    });
    Ok(named.filter(|s| !s.effects.is_empty()).collect())
}

/// The name of a style and its effects as they stand in the file.
fn style(own: &[u8]) -> Option<(String, &[u8])> {
    let about = versioned(own)?;
    let name = plain(&text(&about, "Nm  ")?);
    let rest = own.get(versioned_long(own)?..)?;
    // The effects are one of the settings; what follows them does no harm.
    let key = b"\0\0\0\0LefxObjc";
    let at = rest.windows(key.len()).position(|w| w == key)?;
    Some((name, &rest[at + key.len()..]))
}

fn used(effects: &crate::doc::LayerEffects, all: &[Pattern]) -> Vec<Pattern> {
    let ids = effects.pattern_ids();
    all.iter()
        .filter(|p| ids.contains(&p.id))
        .cloned()
        .collect()
}

/// A picture of one pixel with an empty layer for every style.
fn psd(styles: &[(String, &[u8])], patterns: &[u8]) -> Vec<u8> {
    let mut out = Out::default();
    out.put(b"8BPS");
    out.u16(1);
    out.zeros(6);
    out.u16(3);
    out.u32(1);
    out.u32(1);
    out.u16(8);
    out.u16(3);
    out.u32(0);
    out.u32(0);
    out.section(false, 2, |out| {
        out.section(false, 2, |out| {
            out.u16(styles.len() as u16);
            for (_, effects) in styles {
                record(out, effects);
            }
            // Four channels, each nothing but how it is packed.
            styles.iter().for_each(|_| out.zeros(8));
        });
        out.u32(0);
        if !patterns.is_empty() {
            out.put(b"8BIMPatt");
            out.section(false, 4, |out| out.put(patterns));
        }
    });
    out.u16(0);
    out.zeros(3);
    out.bytes
}

fn record(out: &mut Out, effects: &[u8]) {
    out.zeros(16);
    out.u16(4);
    for channel in [0xffff, 0, 1, 2] {
        out.u16(channel);
        out.u32(2);
    }
    out.put(b"8BIMnorm");
    out.put(&[255, 0, 0, 0]);
    out.section(false, 1, |out| {
        out.u32(0);
        out.u32(0);
        out.zeros(4);
        // Several effects of a kind stand in a block of another name.
        let many = effects.windows(5).any(|w| w == b"Multi");
        out.put(if many { b"8BIMlmfx" } else { b"8BIMlfx2" });
        out.section(false, 4, |out| {
            out.u32(0);
            out.u32(16);
            out.put(effects);
        });
    });
}
