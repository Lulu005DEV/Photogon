//! Gradient files, which are settings like those in a PSD, and pattern files.

use ag_psd::descriptor::DescriptorValue as V;

use crate::fill::Pattern;
use crate::fill::library::NamedRamp;
use crate::io::psd::presets::{Cursor, Notes, Warnings, gradient, inner, pattern, text, versioned};

pub fn read(bytes: &[u8]) -> Result<Vec<NamedRamp>, String> {
    let mut c = Cursor::new(bytes);
    if c.tag() != Some(*b"8BGR") {
        return Err("That is no gradient file.".into());
    }
    if c.u16() != Some(5) {
        return Err("Gradient files from before Photoshop 6 can't be read.".into());
    }
    let damaged = || "The gradient file is damaged.".to_owned();
    let all = versioned(c.rest()).ok_or_else(damaged)?;
    let Some(V::List(list)) = all.get("GrdL") else {
        return Err(damaged());
    };
    let mut warnings = Warnings::default();
    let mut notes = Notes {
        layer: "",
        warnings: &mut warnings,
    };
    let one = |v: &V| {
        let V::Descriptor(d) = v else { return None };
        let name = text(inner(d, "Grad")?, "Nm  ").unwrap_or_default();
        let ramp = gradient(&mut notes, d)?.ramp;
        Some(NamedRamp {
            name: plain(&name),
            ramp,
        })
    };
    Ok(list.iter().filter_map(one).collect())
}

pub fn patterns(bytes: &[u8]) -> Result<Vec<Pattern>, String> {
    let mut c = Cursor::new(bytes);
    if c.tag() != Some(*b"8BPT") || c.u16() != Some(1) {
        return Err("That is no pattern file.".into());
    }
    let count = c.u32().unwrap_or(0);
    let mut out = Vec::new();
    for _ in 0..count.min(10_000) {
        match pattern(&mut c) {
            Some((_, mut p)) => {
                p.name = plain(&p.name);
                out.push(p);
            }
            // One that is too large or damaged; the next can't be found.
            None => break,
        }
    }
    Ok(out)
}

/// Names that come with Photoshop hold their translations: "$$$/key=Name".
pub fn plain(name: &str) -> String {
    let name = name.trim_end_matches('\0').trim();
    match name.strip_prefix("$$$/").and_then(|n| n.split_once('=')) {
        Some((_, name)) => name.to_owned(),
        None if name.is_empty() => "Untitled".into(),
        None => name.to_owned(),
    }
}
