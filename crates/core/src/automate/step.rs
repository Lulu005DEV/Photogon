//! The things an action can do, and running them on a document.

use std::collections::BTreeMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, PoisonError};

use serde::{Deserialize, Serialize};

use super::Edit;
use crate::adjust::Adjustment;
use crate::develop::Develop;
use crate::doc::Document;
use crate::filter::Filter;
use crate::filter::window::Large;
use crate::text::FontLibrary;
use crate::transform::{Method, Turn, scale_image, turn_image};

/// The fonts, shared between the program and whatever runs a step.
pub type Fonts = Arc<Mutex<FontLibrary>>;

/// What a step needs besides the document.
#[derive(Clone)]
pub struct Run<'a> {
    pub fonts: &'a Fonts,
    /// Values a script reads with `variable("name")`.
    pub vars: &'a BTreeMap<String, String>,
    /// Set from outside to stop a script that is running.
    pub cancel: Option<Arc<AtomicBool>>,
}

/// One thing an action does. Adjustments and filters work on the active
/// layer, like the menus; sizes and turns work on the whole image.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Step {
    Adjust(Adjustment),
    Filter(Filter),
    /// Camera Raw Filter.
    Develop(Box<Develop>),
    /// Blur Gallery, Lens Blur, Lighting Effects or Displace.
    Large(Box<Large>),
    /// Image Size with these pixel sizes.
    ImageSize {
        width: u32,
        height: u32,
        #[serde(default)]
        method: Method,
        /// Layer styles are scaled too.
        #[serde(default)]
        styles: bool,
    },
    /// As large as fits in the box, keeping the proportions. Without
    /// `enlarge`, a picture that is already smaller is left alone.
    Fit {
        width: u32,
        height: u32,
        enlarge: bool,
    },
    Turn(Turn),
    Flatten,
    /// A change to the selection, the layers or the pixels.
    Edit(Box<Edit>),
    /// A Photogon script (see `run_script`).
    Script(String),
}

/// `BlackWhite { .. }` or `GaussianBlur` as "Black White" or "Gaussian Blur".
pub fn readable(debug: &str) -> String {
    let name = debug.split(['(', ' ', '{']).next().unwrap_or(debug);
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if i > 0 && c.is_uppercase() {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

fn turn_name(turn: Turn) -> &'static str {
    match turn {
        Turn::Clockwise => "Rotate 90° clockwise",
        Turn::CounterClockwise => "Rotate 90° counter-clockwise",
        Turn::Half => "Rotate 180°",
        Turn::FlipHorizontal => "Flip horizontal",
        Turn::FlipVertical => "Flip vertical",
    }
}

impl Step {
    /// The words shown in the Actions panel.
    pub fn label(&self) -> String {
        match self {
            Self::Adjust(a) => format!("Adjustment: {}", readable(&format!("{a:?}"))),
            Self::Filter(f) => format!("Filter: {}", readable(&format!("{f:?}"))),
            Self::Develop(_) => "Filter: Camera Raw".to_owned(),
            Self::Large(work) => format!("Filter: {}", work.name()),
            Self::ImageSize { width, height, .. } => format!("Image Size {width} × {height} px"),
            Self::Fit {
                width,
                height,
                enlarge,
            } => format!(
                "Fit Image inside {width} × {height} px{}",
                if *enlarge { "" } else { " (never enlarge)" }
            ),
            Self::Turn(t) => turn_name(*t).to_owned(),
            Self::Flatten => "Flatten Image".to_owned(),
            Self::Edit(e) => e.label(),
            Self::Script(s) => format!("Script ({} lines)", s.lines().count()),
        }
    }

    /// Runs the step. `Ok` carries anything worth telling the person (a step
    /// that found nothing to do, for example); `Err` means it could not run.
    pub fn run(&self, doc: &mut Document, with: &Run) -> Result<Vec<String>, String> {
        match self {
            Self::Edit(e) => e.run(doc, with.fonts),
            Self::Adjust(a) => on_active(doc, self, |d, id| d.apply_work(id, &a.clone().into())),
            Self::Filter(f) => on_active(doc, self, |d, id| d.apply_work(id, &(*f).into())),
            Self::Develop(settings) => on_active(doc, self, |d, id| {
                d.apply_work(id, &Develop::clone(settings).into())
            }),
            Self::Large(work) => on_active(doc, self, |d, id| {
                d.apply_work(id, &Large::clone(work).into())
            }),
            Self::ImageSize {
                width,
                height,
                method,
                styles,
            } => resize(doc, with, (*width, *height), *method, *styles),
            Self::Fit {
                width,
                height,
                enlarge,
            } => {
                let scale = (f64::from(*width) / f64::from(doc.width.max(1)))
                    .min(f64::from(*height) / f64::from(doc.height.max(1)));
                if scale >= 1.0 && !enlarge {
                    return Ok(Vec::new());
                }
                let side = |v: u32| (f64::from(v) * scale).round().max(1.0) as u32;
                let size = (side(doc.width), side(doc.height));
                resize(doc, with, size, Method::Automatic, true)
            }
            Self::Turn(t) => {
                turn_image(doc, *t, &mut lock(with.fonts));
                Ok(Vec::new())
            }
            Self::Flatten => {
                doc.flatten_image();
                Ok(Vec::new())
            }
            Self::Script(source) => super::run_script(source, doc, with),
        }
    }
}

pub(super) fn lock(fonts: &Fonts) -> std::sync::MutexGuard<'_, FontLibrary> {
    fonts.lock().unwrap_or_else(PoisonError::into_inner)
}

fn resize(
    doc: &mut Document,
    with: &Run,
    (width, height): (u32, u32),
    method: Method,
    styles: bool,
) -> Result<Vec<String>, String> {
    if !scale_image(doc, (width, height), method, styles, &mut lock(with.fonts)) {
        return Err(format!(
            "{width} × {height} px is not a size Photogon can make"
        ));
    }
    Ok(Vec::new())
}

fn on_active(
    doc: &mut Document,
    step: &Step,
    apply: impl FnOnce(&mut Document, crate::LayerId) -> bool,
) -> Result<Vec<String>, String> {
    let Some(id) = doc.active else {
        return Err("there is no active layer".to_owned());
    };
    if apply(doc, id) {
        Ok(Vec::new())
    } else {
        Ok(vec![format!(
            "{} changed nothing: the active layer is not a pixel layer, or is locked.",
            step.label()
        )])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_made_readable() {
        assert_eq!(readable("GaussianBlur { radius: 2.0 }"), "Gaussian Blur");
        assert_eq!(readable("Invert"), "Invert");
        assert_eq!(readable("Levels([..])"), "Levels");
    }
}
