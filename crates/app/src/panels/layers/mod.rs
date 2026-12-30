//! The Layers panel.

mod cells;
mod clicks;
mod clip_line;
mod drag;
mod drop;
mod effects;
mod eyes;
mod filter;
pub use filter::By as FilterBy;
mod footer;
mod fx_state;
mod header;
mod info;
mod locks;
mod marks;
mod row;
mod select;
mod smart_drag;
mod smart_menu;
mod smart_rows;
mod thumb_picture;
mod thumbs;

pub use clicks::load_selection;
pub use drag::{LayerDrag, StyleDrag};
pub use eyes::solo;
pub use footer::show as footer;
pub use fx_state::FxList;
pub use thumbs::Thumbnails;

use egui::{ScrollArea, Ui};
use photogon_core::LayerId;

use super::fill::Fill;
use crate::app::PhotogonApp;

/// Panel-only state that is not part of any document.
#[derive(Default)]
pub struct LayerPanel {
    /// Layer being renamed and the text typed so far.
    pub renaming: Option<(LayerId, String)>,
    /// The controls of the active adjustment layer.
    pub adjusting: super::adjusting::Adjusting,
    pub channels: super::channel_thumbs::Thumbs,
    /// Which channel the Blend If sliders are showing.
    pub blend_channel: usize,
    /// The Layer Comps section.
    pub comps: CompsPanel,
    /// The pictures of the Adjustments panel's presets.
    pub looks: crate::panels::look_tiles::Tiles,
    /// How the files of linked smart objects are.
    pub links: crate::commands::smart::LinkWatch,
    /// What the search bar is looking for.
    pub filter: filter::Filter,
    /// A drag down the eyes: what each one it passes becomes, and where it was.
    eyes: Option<eyes::Sweep>,
}

/// What the Layer Comps section remembers between frames.
#[derive(Default)]
pub struct CompsPanel {
    pub selected: Option<u32>,
    /// Text for the next new comp, or the new name for a rename.
    pub name: String,
    /// Parts a new comp leaves out: visibility, position, appearance.
    pub skip: [bool; 3],
}

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    if app.tab().is_none() {
        ui.weak("No document");
        return;
    }
    if app.tab().is_some_and(|t| super::sheets::has(&t.doc)) {
        ui.weak(super::sheets::NOTE);
        return;
    }
    if let Some(name) = app
        .tab()
        .and_then(|t| Some(t.channel_edit.as_ref()?.name.clone()))
    {
        ui.weak(format!("The channel \"{name}\" is open by itself."));
        if ui.button("Back to the Picture").clicked() {
            app.leave_channel();
        }
        return;
    }
    // The list takes the height the rest of the panel leaves.
    let fill = Fill::start(ui, "layers-fill", app.workspace.room);
    filter::bar(&mut app.layer_panel.filter, ui);
    header::show(app, ui);
    locks::show(app, ui);
    let expand = app.settings.panels.expand_new_effects;
    if let Some(tab) = app.tab_mut() {
        tab.fx.notice(&tab.doc, expand);
    }
    let rows = app
        .tab()
        .map(|t| app.layer_panel.filter.rows(&t.doc))
        .unwrap_or_default();
    let picked = app.tab().map(|t| t.targets()).unwrap_or_default();
    ScrollArea::vertical()
        .id_salt("layers")
        .max_height(fill.list)
        .min_scrolled_height(fill.list)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let (mut places, mut spots) = (Vec::new(), Vec::new());
            for &r in &rows {
                places.extend(row::show(app, ui, r, &rows, &picked));
                effects::rows(app, ui, r);
                smart_rows::rows(app, ui, r, &mut spots);
            }
            if rows.is_empty() {
                ui.weak("No layers match");
            }
            eyes::sweep(app, ui, &places);
            clip_line::show(app, ui, &places);
            drop::on_list(app, ui, &places);
            smart_drag::drop(app, ui, &places, &spots);
        });
    fill.finish(ui);
}
