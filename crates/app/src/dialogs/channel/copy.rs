//! Duplicate Channel: as a channel of the same picture or as a new one.

use egui::{ComboBox, Context, TextEdit, Ui};
use photogon_core::Plane;
use photogon_core::doc::{ChannelId, ChannelKind};
use photogon_core::mode::Plate;

use super::super::{Outcome, frame};
use crate::app::PhotogonApp;
use crate::channel_edit::picture_of;
use crate::session::Tab;

/// What is copied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelSource {
    /// One of the picture's own channels.
    Plate(Plate),
    Saved(ChannelId),
}

pub struct CopyChannel {
    from: ChannelSource,
    of: String,
    name: String,
    /// A picture of its own.
    new: bool,
    invert: bool,
}

impl CopyChannel {
    pub fn new(tab: &Tab, from: ChannelSource) -> Self {
        let of = match from {
            ChannelSource::Plate(plate) => plate.label().to_owned(),
            ChannelSource::Saved(id) => {
                let channel = tab.main_doc().channel(id);
                channel.map_or_else(String::new, |c| c.name.clone())
            }
        };
        Self {
            from,
            name: format!("{of} copy"),
            of,
            new: false,
            invert: false,
        }
    }

    fn body(&mut self, ui: &mut Ui, picture: &str) {
        ui.label(format!("Duplicate: {}", self.of));
        ui.horizontal(|ui| {
            let label = ui.label("As");
            let field = TextEdit::singleline(&mut self.name).desired_width(200.0);
            let field = ui.add(field).labelled_by(label.id);
            crate::widgets::offer_first(ui, &field);
        });
        ui.horizontal(|ui| {
            let label = ui.label("Document");
            ComboBox::from_id_salt("channel-to")
                .selected_text(if self.new { "New" } else { picture })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.new, false, picture);
                    ui.selectable_value(&mut self.new, true, "New");
                })
                .response
                .labelled_by(label.id);
        });
        ui.checkbox(&mut self.invert, "Invert");
    }

    fn plane(&self, tab: &Tab) -> Option<(Plane<u8>, ChannelKind)> {
        let doc = &tab.doc;
        let (mut plane, kind) = match self.from {
            ChannelSource::Plate(plate) => (doc.plate_plane(Some(plate)), ChannelKind::Alpha),
            ChannelSource::Saved(id) => {
                let channel = doc.channel(id)?;
                (channel.plane.clone(), channel.kind)
            }
        };
        if self.invert {
            plane.update_rect(doc.canvas(), |_, _, v| 255 - v);
        }
        Some((plane, kind))
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut CopyChannel) -> Outcome {
    let picture = app.tab().map_or_else(String::new, |t| t.name.clone());
    match frame(ctx, "Duplicate Channel", "OK", |ui| d.body(ui, &picture)) {
        None => return Outcome::Keep,
        Some(false) => return Outcome::Close,
        Some(true) => {}
    }
    let name = d.name.trim().to_owned();
    let Some((plane, kind)) = app.tab().and_then(|t| d.plane(t)) else {
        return Outcome::Close;
    };
    if d.new {
        let made = app.tab().map(|t| picture_of(&plane, &t.doc));
        if let Some(doc) = made {
            app.new_named(doc, Some(name).filter(|n| !n.is_empty()));
        }
        return Outcome::Close;
    }
    let made = app.tab_mut().map(|tab| {
        tab.edit("Duplicate Channel", |doc| {
            let name = Some(name).filter(|n| !n.is_empty());
            doc.add_channel(name, kind, plane)
        })
    });
    if let Some(id) = made {
        app.enter_channel(id);
    }
    Outcome::Close
}
