//! What else an action can do: selections, layers, text and painting.

use serde::{Deserialize, Serialize};

use super::acts::Act;
use super::brushed::Brushed;
use super::changes::{Change, kind_name};
use super::packed::Packed;
use super::step::Fonts;
use crate::blend::BlendMode;
use crate::color::Rgba8;
use crate::doc::{Document, Layer, LayerId, LayerKind, LayerProps, Matrix};
use crate::select::fill_with::{Paint, Style};
use crate::select::{self, fill_with};
use crate::transform::{Quality, free_transform, refresh};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Edit {
    Act(Act),
    Select(Packed),
    /// The layer of this name is worked on from here.
    Pick(String),
    /// Above the active layer, with a mask if it had one.
    NewLayer(Box<LayerProps>, Option<Packed>),
    Change(Box<Change>),
    /// Up or down in its group by so many places.
    Order(i32),
    Fill {
        color: Rgba8,
        opacity: f32,
        blend: BlendMode,
        /// Transparent parts stay as they are.
        #[serde(default)]
        preserve: bool,
    },
    Transform(Matrix),
    Paint(Box<Brushed>),
}

impl Edit {
    pub fn label(&self) -> String {
        match self {
            Self::Act(a) => a.label().to_owned(),
            Self::Select(_) => "Set selection".to_owned(),
            Self::Pick(name) => format!("Select layer \u{201c}{name}\u{201d}"),
            Self::NewLayer(props, _) => match &props.kind {
                LayerKind::Text(t) => format!("New text \u{201c}{}\u{201d}", short(&t.text)),
                kind => format!("New {}layer", kind_name(kind)),
            },
            Self::Change(c) => c.label(),
            Self::Order(n) if *n > 0 => format!("Move layer up {n}"),
            Self::Order(n) => format!("Move layer down {}", -n),
            Self::Fill { .. } => "Fill".to_owned(),
            Self::Transform(_) => "Free Transform".to_owned(),
            Self::Paint(p) => format!("{} stroke", p.tool),
        }
    }

    pub fn run(&self, doc: &mut Document, fonts: &Fonts) -> Result<Vec<String>, String> {
        let nothing = || vec![format!("{} changed nothing.", self.label())];
        let active = doc.active.ok_or("there is no active layer");
        let done = match self {
            Self::Act(a) => a.run(doc),
            Self::Select(packed) => {
                let plane = packed.plane().ok_or("the selection is damaged")?;
                let plane = select::bounded(plane, doc.canvas());
                doc.selection = (!plane.content_bounds().is_empty()).then_some(plane);
                true
            }
            Self::Pick(name) => {
                let rows = doc.all_rows();
                let named = |id: LayerId| doc.layer(id).is_some_and(|l| l.props.name == *name);
                let found = rows.iter().map(|r| r.id).find(|&id| named(id));
                // Whatever it is called there, there is one at the bottom.
                let bottom = (name == "Background").then(|| doc.root().first().copied());
                let Some(id) = found.or(bottom.flatten()) else {
                    return Err(format!("there is no layer called \u{201c}{name}\u{201d}"));
                };
                doc.active = Some(id);
                true
            }
            Self::NewLayer(props, mask) => {
                let mut layer = Layer::raster(doc.allocate_id(), "");
                layer.props = (**props).clone();
                layer.props.name = doc.unique_or(&layer.props.name);
                layer.mask = mask.as_ref().and_then(Packed::plane).map(|m| {
                    let (dx, dy) = layer.props.offset;
                    crate::transform::shift_plane(&m, -dx, -dy)
                });
                let id = doc.insert_above_active(layer);
                doc.active = Some(id);
                redraw(doc, id, fonts);
                true
            }
            Self::Change(change) => {
                let id = active?;
                change.put(doc, id)?;
                redraw(doc, id, fonts);
                true
            }
            Self::Order(by) => {
                let id = active?;
                (0..by.abs()).fold(false, |any, _| doc.raise(id, *by > 0) | any)
            }
            &Self::Fill {
                color,
                opacity,
                blend,
                preserve,
            } => {
                let style = Style {
                    opacity,
                    mode: blend,
                    preserve,
                };
                fill_with::fill(doc, active?, &Paint::Colour(color), style)
            }
            Self::Transform(m) => {
                let id = active?;
                let map = kurbo::Affine::new(*m);
                let mut fonts = fonts
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                free_transform(doc, id, map, Quality::Automatic, &mut fonts)
            }
            Self::Paint(p) => p.run(doc, active?),
        };
        Ok(if done { Vec::new() } else { nothing() })
    }
}

fn short(text: &str) -> String {
    let line = text.lines().next().unwrap_or_default();
    match line.char_indices().nth(24) {
        Some((at, _)) => format!("{}…", &line[..at]),
        None => line.to_owned(),
    }
}

/// Text, shapes and smart objects are drawn from their description.
fn redraw(doc: &mut Document, id: LayerId, fonts: &Fonts) {
    let mut fonts = fonts
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    refresh(doc, id, &mut fonts);
}

impl Document {
    /// `name` if no layer has it yet, otherwise with a number behind it.
    fn unique_or(&self, name: &str) -> String {
        let taken = |n: &str| self.layers().any(|l| l.props.name == n);
        if !taken(name) {
            return name.to_owned();
        }
        let stem = name.trim_end_matches(|c: char| c.is_ascii_digit()).trim();
        self.unique_name(if stem.is_empty() { name } else { stem })
    }
}

/// A map that makes everything `by` times as large, before `m`.
pub(super) fn grown(m: Matrix, by: f64) -> Matrix {
    (kurbo::Affine::scale(by) * kurbo::Affine::new(m)).as_coeffs()
}
