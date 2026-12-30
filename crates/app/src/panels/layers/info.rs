//! The facts a row shows, copied out so the document can be edited while drawing.

use egui::{TextureHandle, Ui};
use photogon_core::doc::{LinkState, Locks, Row};
use photogon_core::{Document, LayerId, LayerKind};

use crate::app::PhotogonApp;
use crate::icons::{self, Prim};
use crate::settings::panels::ThumbSize;

/// What stands for the layer itself.
pub(super) enum Face {
    Picture(TextureHandle),
    /// Text: a "T".
    Letter,
    /// An adjustment, by its kind.
    Kind(&'static [Prim]),
    Folder,
}

pub(super) struct Info {
    pub name: String,
    pub visible: bool,
    pub clipped: bool,
    pub styled: bool,
    pub mask_off: bool,
    pub mask_linked: bool,
    pub expanded: Option<bool>,
    pub face: Option<Face>,
    pub adjustment: bool,
    /// A smart object, which keeps its original.
    pub smart: bool,
    /// How the file is that its original is linked to.
    pub link_state: Option<LinkState>,
    /// It is a frame: whether that is empty.
    pub frame: Option<bool>,
    /// It has filters that can be changed.
    pub filtered: bool,
    pub shape: bool,
    pub mask: Option<TextureHandle>,
    /// The vector mask, and whether it is switched off.
    pub vector: Option<(TextureHandle, bool)>,
    pub locks: Locks,
    pub link: u32,
    pub label: u8,
    bytes: usize,
    /// Layers are clipped to it: its name is underlined.
    pub base: bool,
    /// The locked layer at the bottom; its name shows in italics.
    pub background: bool,
}

impl Info {
    /// Hover text: what the layer holds in memory. Saved files are smaller.
    pub fn size_tip(&self) -> String {
        let kb = self.bytes as f64 / 1024.0;
        if kb >= 1024.0 {
            format!("{}: {:.1} MB of stored pixels", self.name, kb / 1024.0)
        } else {
            format!("{}: {:.0} KB of stored pixels", self.name, kb)
        }
    }
}

/// Whether the layer above this one is clipped to it.
fn is_base(doc: &Document, id: LayerId) -> bool {
    let clipped = |id| doc.layer(id).is_some_and(|l| l.props.clipped);
    let beside = doc.siblings(doc.parent_of(id));
    let above = beside.iter().skip_while(|&&i| i != id).nth(1);
    !clipped(id) && above.is_some_and(|&a| clipped(a))
}

pub(super) fn info(app: &mut PhotogonApp, ui: &Ui, row: Row) -> Option<Info> {
    let tab = app.tabs.get(app.current)?;
    let canvas = (tab.doc.width, tab.doc.height);
    let layer = tab.doc.layer(row.id)?;
    let props = &layer.props;
    let library = &tab.doc.extras.patterns;
    app.thumbnails.options(&app.settings.panels);
    app.thumbnails.hold = app.tools.pressed;
    let thumbs = app.settings.panels.thumbs != ThumbSize::None;
    let images = &mut app.thumbnails;
    let face = match &props.kind {
        LayerKind::Group { .. } => Some(Face::Folder),
        LayerKind::Text(_) => Some(Face::Letter),
        LayerKind::Adjustment(a) => Some(Face::Kind(icons::adjustment_of(a))),
        _ if !thumbs => None,
        LayerKind::Fill(fill) => Some(Face::Picture(images.fill(
            ui.ctx(),
            layer,
            canvas,
            fill,
            library,
        ))),
        _ => Some(Face::Picture(images.pixels(
            ui.ctx(),
            layer,
            canvas,
            (&tab.doc.own(), &tab.colors()),
        ))),
    };
    let (mask, vector) = if thumbs {
        let vector = props.vector_mask.as_ref();
        (
            images.mask(ui.ctx(), layer, canvas),
            vector.and_then(|v| Some((images.vector(ui.ctx(), layer, canvas)?, v.disabled))),
        )
    } else {
        (None, None)
    };
    Some(Info {
        name: props.name.clone(),
        visible: props.visible,
        clipped: props.clipped,
        styled: !props.effects.is_empty(),
        mask_off: props.mask_disabled,
        mask_linked: !props.mask_unlinked,
        expanded: match props.kind {
            LayerKind::Group { expanded, .. } => Some(expanded),
            _ => None,
        },
        face,
        adjustment: matches!(props.kind, LayerKind::Adjustment(_)),
        smart: matches!(props.kind, LayerKind::Smart(_)),
        link_state: tab
            .doc
            .source_of(layer.id)
            .and_then(|s| app.layer_panel.links.state(&tab.doc, s.id)),
        frame: layer.frame().map(|_| tab.doc.is_empty_frame(layer.id)),
        filtered: matches!(&props.kind, LayerKind::Smart(s) if !s.filters.is_empty()),
        shape: matches!(props.kind, LayerKind::Shape(_)),
        mask,
        vector,
        locks: layer.locks(),
        link: props.link,
        label: props.label,
        bytes: layer.stored_bytes(),
        base: is_base(&tab.doc, layer.id),
        background: props.background,
    })
}
