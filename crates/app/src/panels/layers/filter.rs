//! Filtering the layer list by kind, name, blend mode and colour label.

use egui::{ComboBox, TextEdit, Ui};
use photogon_core::blend::BlendMode;
use photogon_core::doc::{LABEL_NAMES, Row};
use photogon_core::{Document, Layer, LayerId, LayerKind};

use crate::icons::{self, Icon};

/// What the layers are filtered by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum By {
    #[default]
    Kind,
    Name,
    Mode,
    Color,
}

const BY: [(By, &str); 4] = [
    (By::Kind, "Kind"),
    (By::Name, "Name"),
    (By::Mode, "Mode"),
    (By::Color, "Color"),
];

/// The buttons of the Kind filter: pixel, adjustment and fill, type, shape
/// and smart object layers.
const KINDS: [(Icon, &str); 5] = [
    (Icon::Image, "Filter for pixel layers"),
    (Icon::Adjust, "Filter for adjustment layers"),
    (Icon::Text, "Filter for type layers"),
    (Icon::Shape, "Filter for shape layers"),
    (Icon::Smart, "Filter for smart objects"),
];

fn kind_of(layer: &Layer) -> Option<usize> {
    Some(match &layer.props.kind {
        LayerKind::Raster => 0,
        LayerKind::Adjustment(_) | LayerKind::Fill(_) => 1,
        LayerKind::Text(_) => 2,
        LayerKind::Shape(_) => 3,
        LayerKind::Smart(_) => 4,
        LayerKind::Group { .. } => return None,
    })
}

/// What the search bar currently asks for.
#[derive(Clone, Debug, Default)]
pub struct Filter {
    pub by: By,
    pub text: String,
    /// The kinds to show; all while none is chosen.
    pub kinds: [bool; 5],
    pub mode: Option<BlendMode>,
    /// A colour label index to show, or any when empty.
    pub label: Option<u8>,
    /// The switch at the end of the row: the filter is kept but not used.
    pub off: bool,
    /// Isolate Layers: only these are listed.
    pub only: Option<Vec<LayerId>>,
    /// The search field takes the keyboard on the next frame.
    pub wanted: bool,
}

impl Filter {
    /// Whether the chosen way of filtering has anything to go by.
    fn asks(&self) -> bool {
        match self.by {
            By::Kind => self.kinds.contains(&true),
            By::Name => !self.text.trim().is_empty(),
            By::Mode => self.mode.is_some(),
            By::Color => self.label.is_some(),
        }
    }

    pub fn is_active(&self) -> bool {
        self.only.is_some() || (self.asks() && !self.off)
    }

    fn accepts(&self, layer: &Layer) -> bool {
        if self
            .only
            .as_ref()
            .is_some_and(|ids| !ids.contains(&layer.id))
        {
            return false;
        }
        if self.off || !self.asks() {
            return true;
        }
        match self.by {
            By::Kind => kind_of(layer).is_some_and(|k| self.kinds[k]),
            By::Name => {
                let needle = self.text.trim().to_lowercase();
                layer.props.name.to_lowercase().contains(&needle)
            }
            By::Mode => self.mode == Some(layer.props.blend),
            By::Color => self.label == Some(layer.props.label),
        }
    }

    /// The rows to list. Without a filter that is the normal tree; with one,
    /// every matching layer, including those inside folded groups.
    pub fn rows(&self, doc: &Document) -> Vec<Row> {
        if !self.is_active() {
            return doc.rows();
        }
        let mut rows = doc.all_rows();
        rows.retain(|r| doc.layer(r.id).is_some_and(|l| self.accepts(l)));
        rows
    }
}

/// One row above the list: what to filter by, the choices for that, and the
/// switch.
pub fn bar(filter: &mut Filter, ui: &mut Ui) {
    if filter.wanted {
        (filter.by, filter.off) = (By::Name, false);
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        let (rect, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
        icons::paint(ui.painter(), rect, Icon::Search, crate::theme::text_dim());
        let name = BY.iter().find(|b| b.0 == filter.by).map_or("", |b| b.1);
        let menu = ComboBox::from_id_salt("layer-filter-by")
            .width(58.0)
            .selected_text(name)
            .show_ui(ui, |ui| {
                for (by, name) in BY {
                    ui.selectable_value(&mut filter.by, by, name);
                }
            })
            .response;
        menu.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Pick a filter type")
        });
        choices(filter, ui);
        let right = egui::Layout::right_to_left(egui::Align::Center);
        ui.with_layout(right, |ui| {
            let mut on = !filter.off;
            let switch = ui.checkbox(&mut on, "");
            switch.widget_info(|| {
                egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, "Layer filtering")
            });
            switch.on_hover_text("Turn layer filtering on or off");
            filter.off = !on;
        });
    });
    if let Some(only) = &filter.only {
        let count = only.len();
        let noun = if count == 1 { "layer" } else { "layers" };
        ui.weak(format!("Isolated: {count} {noun}"));
    }
}

fn choices(filter: &mut Filter, ui: &mut Ui) {
    let room = ui.available_width() - 30.0;
    match filter.by {
        By::Kind => {
            for (on, (icon, tip)) in filter.kinds.iter_mut().zip(KINDS) {
                if icons::button(ui, icon, tip, *on, 22.0).clicked() {
                    *on = !*on;
                }
            }
        }
        By::Name => {
            let field = TextEdit::singleline(&mut filter.text)
                .hint_text("Search layers")
                .desired_width(room.max(60.0));
            let field = ui.add(field);
            field.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Search layers")
            });
            if std::mem::take(&mut filter.wanted) {
                field.request_focus();
            }
        }
        By::Mode => {
            let shown = filter.mode.map_or("Any mode", BlendMode::label);
            ComboBox::from_id_salt("layer-filter-mode")
                .width(room.max(60.0))
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut filter.mode, None, "Any mode");
                    for mode in BlendMode::ALL {
                        ui.selectable_value(&mut filter.mode, Some(mode), mode.label());
                    }
                });
        }
        By::Color => {
            let shown = filter
                .label
                .map_or("Any color", |l| LABEL_NAMES[usize::from(l) % 8]);
            ComboBox::from_id_salt("layer-color")
                .width(room.max(60.0))
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut filter.label, None, "Any color");
                    for (i, name) in LABEL_NAMES.iter().enumerate() {
                        ui.selectable_value(&mut filter.label, Some(i as u8), *name);
                    }
                });
        }
    }
}
