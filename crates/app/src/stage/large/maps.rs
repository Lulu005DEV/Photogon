//! Taking a mask or a channel along as the map of a filter.

use egui::{ComboBox, Ui};
use photogon_core::doc::ChannelId;
use photogon_core::filter::window::{Large, Sheet, Texture};
use photogon_core::{Document, LayerId};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Source {
    #[default]
    None,
    Transparency,
    LayerMask,
    Channel(ChannelId),
    /// What the filter kept from before.
    Kept,
}

impl Source {
    pub(super) fn kept(large: &Large) -> Self {
        let some = match large {
            Large::LensBlur(l) => l.depth.is_some(),
            Large::Lighting(l) => matches!(l.texture, Texture::Map(_)),
            _ => false,
        };
        if some { Self::Kept } else { Self::None }
    }

    /// Its numbers over the canvas.
    pub(super) fn sheet(self, doc: &Document, layer: LayerId) -> Option<Sheet> {
        let canvas = doc.canvas();
        match self {
            Self::None | Self::Kept => None,
            Self::Transparency => {
                let px = doc.layer(layer)?.read_canvas(canvas);
                let bytes = px.iter().map(|p| (p[3] * 255.0).round() as u8).collect();
                Sheet::new(canvas.w as u32, canvas.h as u32, 1, bytes)
            }
            Self::LayerMask => {
                let l = doc.layer(layer)?;
                let (dx, dy) = l.props.offset;
                Sheet::of_plane(l.mask.as_ref()?, canvas.translate(-dx, -dy))
            }
            Self::Channel(id) => Sheet::of_plane(&doc.channel(id)?.plane, canvas),
        }
    }
}

/// A list of what a map can come from. `own` are entries before the masks.
/// True when another was chosen.
pub(super) fn choose(
    ui: &mut Ui,
    label: &str,
    source: &mut Source,
    doc: &Document,
    layer: LayerId,
) -> bool {
    let before = *source;
    let mut all = vec![(Source::None, "None".to_owned())];
    if before == Source::Kept {
        all.push((Source::Kept, "Kept Map".to_owned()));
    }
    all.push((Source::Transparency, "Transparency".to_owned()));
    if doc.layer(layer).is_some_and(|l| l.mask.is_some()) {
        all.push((Source::LayerMask, "Layer Mask".to_owned()));
    }
    let channels = doc.channels().iter();
    all.extend(channels.map(|c| (Source::Channel(c.id), c.name.clone())));
    let shown = all.iter().find(|a| a.0 == before).map_or("", |a| &a.1);
    let text = ui.label(label);
    ComboBox::from_id_salt(label)
        .selected_text(shown)
        .width(150.0)
        .show_ui(ui, |ui| {
            for (s, name) in &all {
                ui.selectable_value(source, *s, name);
            }
        })
        .response
        .labelled_by(text.id);
    *source != before
}
