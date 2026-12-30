//! New spot channel and channel options.

mod copy;

use crate::widgets::Slider;
use egui::{Context, Ui};
use photogon_core::doc::{ChannelId, ChannelKind, Document, SheetInk};
use photogon_core::{LayerId, Plane, Rgba8};

pub use copy::{ChannelSource, CopyChannel, show as show_copy};

use super::{Outcome, frame};
use crate::app::PhotogonApp;
use crate::color_picker::solid_box;

pub enum ChannelDialog {
    Spot {
        name: String,
        color: Rgba8,
        solidity: u8,
    },
    Options {
        id: ChannelId,
        name: String,
        spot: Option<(Rgba8, u8)>,
    },
    /// A channel of a Multichannel picture.
    Sheet {
        id: LayerId,
        name: String,
        color: Rgba8,
        solidity: u8,
    },
}

impl ChannelDialog {
    pub fn spot() -> Self {
        Self::Spot {
            name: String::new(),
            color: [220, 40, 40, 255],
            solidity: 100,
        }
    }

    pub fn options(doc: &Document, id: ChannelId) -> Option<Self> {
        let c = doc.channel(id)?;
        let spot = match c.kind {
            ChannelKind::Spot { color, solidity } => Some((color, solidity)),
            ChannelKind::Alpha => None,
        };
        Some(Self::Options {
            id,
            name: c.name.clone(),
            spot,
        })
    }

    pub fn sheet(doc: &Document, id: LayerId) -> Option<Self> {
        let props = &doc.layer(id)?.props;
        let ink = props.ink.unwrap_or_default();
        Some(Self::Sheet {
            id,
            name: props.name.clone(),
            color: ink.color,
            solidity: ink.solidity,
        })
    }

    fn title(&self) -> &'static str {
        match self {
            Self::Spot { .. } => "New spot channel",
            Self::Options { .. } | Self::Sheet { .. } => "Channel options",
        }
    }

    fn body(&mut self, ui: &mut Ui) {
        let (name, ink_settings) = match self {
            Self::Spot {
                name,
                color,
                solidity,
            }
            | Self::Sheet {
                name,
                color,
                solidity,
                ..
            } => (name, Some((color, solidity))),
            Self::Options { name, spot, .. } => (name, spot.as_mut().map(|(c, s)| (c, s))),
        };
        ui.horizontal(|ui| {
            ui.label("Name");
            ui.text_edit_singleline(name);
        });
        if let Some((color, solidity)) = ink_settings {
            ink(ui, color, solidity);
        }
    }

    fn apply(&self, app: &mut PhotogonApp) {
        let Some(tab) = app.tab_mut() else {
            return;
        };
        match self {
            Self::Spot {
                name,
                color,
                solidity,
            } => {
                let kind = ChannelKind::Spot {
                    color: *color,
                    solidity: *solidity,
                };
                let name = Some(name.trim().to_owned()).filter(|n| !n.is_empty());
                if crate::panels::sheets::has(&tab.doc) {
                    let (color, solidity) = (*color, *solidity);
                    tab.new_sheet(name, SheetInk { color, solidity });
                    return;
                }
                let id = tab.edit("New Spot Channel", |doc| {
                    let id = doc.add_channel(name, kind, Plane::new(0));
                    if let Some(c) = doc.channel_mut(id) {
                        c.visible = true;
                    }
                    id
                });
                tab.channel = Some(id);
            }
            Self::Sheet {
                id,
                name,
                color,
                solidity,
            } => {
                tab.edit("Channel Options", |doc| {
                    if let Some(l) = doc.layer_mut(*id) {
                        l.props.name = name.trim().to_owned();
                        l.props.ink = Some(SheetInk {
                            color: *color,
                            solidity: *solidity,
                        });
                    }
                });
            }
            Self::Options { id, name, spot } => {
                tab.edit("Channel Options", |doc| {
                    let Some(c) = doc.channel_mut(*id) else {
                        return;
                    };
                    c.name = name.trim().to_owned();
                    if let Some((color, solidity)) = spot {
                        c.kind = ChannelKind::Spot {
                            color: *color,
                            solidity: *solidity,
                        };
                    }
                });
            }
        }
    }
}

fn ink(ui: &mut Ui, color: &mut Rgba8, solidity: &mut u8) {
    ui.horizontal(|ui| {
        ui.label("Ink color");
        solid_box(ui, "Ink color", color);
    });
    ui.add(Slider::new(solidity, 0..=100).suffix("%").text("Solidity"));
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, dialog: &mut ChannelDialog) -> Outcome {
    match frame(ctx, dialog.title(), "OK", |ui| dialog.body(ui)) {
        Some(true) => {
            dialog.apply(app);
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}
