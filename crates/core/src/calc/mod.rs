//! Apply Image and Calculations: combining channels with blend modes.

mod apply;

pub use apply::{ApplyImage, Calculation, Target, apply_image, calculate};

use crate::color::luma;
use crate::composite::render_whole;
use crate::doc::{ChannelId, Document, LayerId};
use crate::geom::IRect;
use crate::mode::ColorMode;
use crate::tile::InkPx;

/// Where an operand's pixels come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// The visible picture, as shown.
    Merged,
    Layer(LayerId),
    /// An alpha or spot channel.
    Channel(ChannelId),
}

/// Which part of the source to use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Component {
    /// All of the colour (Calculations turn it to gray).
    Whole,
    /// One of the picture's own channels, by its place.
    One(u8),
    /// Brightness.
    Gray,
    /// The source's opacity.
    Transparency,
}

impl Component {
    /// What there is to choose from in a color mode, with names.
    pub fn list(mode: &ColorMode) -> Vec<(Self, &'static str)> {
        let names = mode.channel_names();
        let mut all = vec![(Self::Whole, names[0])];
        for (i, name) in (0u8..).zip(&names[1..]) {
            all.push((Self::One(i), name));
        }
        all.push((Self::Gray, "Gray"));
        all.push((Self::Transparency, "Transparency"));
        all
    }
}

/// Where channel `i` is in a pixel with all its numbers.
fn place(i: u8) -> usize {
    [0, 1, 2, 4][usize::from(i.min(3))]
}

/// How bright a pixel is, by the mode it is in.
fn bright(mode: &ColorMode, p: InkPx) -> f32 {
    match mode {
        ColorMode::Cmyk => luma(p[0], p[1], p[2]) * p[4],
        ColorMode::Lab => p[0],
        _ => luma(p[0], p[1], p[2]),
    }
}

/// One input: a source, the part of it to use, and whether to invert it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Operand {
    pub source: Source,
    pub component: Component,
    pub invert: bool,
}

impl Operand {
    pub fn new(source: Source, component: Component) -> Self {
        Self {
            source,
            component,
            invert: false,
        }
    }

    /// The operand's pixels over `rect` with all their numbers, or `None` if
    /// its source is gone. Anything but `Whole` comes back as opaque gray.
    pub fn read(&self, doc: &Document, rect: IRect) -> Option<Vec<InkPx>> {
        let mut pixels = match self.source {
            Source::Merged => render_whole(doc, rect),
            Source::Layer(id) => doc.layer(id)?.read_whole(rect),
            Source::Channel(id) => doc
                .channel(id)?
                .plane
                .read_rect(rect)
                .into_iter()
                .map(|v| {
                    let v = f32::from(v) / 255.0;
                    [v, v, v, 1.0, v]
                })
                .collect(),
        };
        let from_channel = matches!(self.source, Source::Channel(_));
        for p in &mut pixels {
            let single = match self.component {
                _ if from_channel => Some(p[0]),
                Component::Whole => None,
                Component::One(i) => Some(p[place(i)]),
                Component::Gray => Some(bright(&doc.info.mode, *p)),
                Component::Transparency => Some(p[3]),
            };
            if let Some(v) = single {
                *p = [v, v, v, 1.0, v];
            }
            if self.invert {
                for c in [0, 1, 2, 4] {
                    p[c] = 1.0 - p[c];
                }
            }
        }
        Some(pixels)
    }
}
