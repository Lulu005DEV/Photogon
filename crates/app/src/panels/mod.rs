//! The panels: what is inside each one, and (in `dock`) where they sit.

mod action_files;
mod action_row;
pub mod action_tiles;
mod actions;
pub mod adjust;
mod adjust_basic;
pub mod adjust_load;
pub mod adjust_more;
mod adjust_new;
mod adjust_range;
pub mod adjust_session;
mod adjust_tools;
pub mod adjusting;
pub mod adjustments;
pub(crate) mod advanced;
mod artboard_controls;
pub mod auto_options;
mod blend_range;
mod brush_grain;
pub mod brush_grid;
mod brush_pages;
mod brush_parts;
mod brush_presets;
pub mod brush_preview;
mod brush_settings;
mod brush_tip_page;
mod brush_ui;
mod brushes;
mod channel_thumbs;
mod channels;
mod character;
mod clone_source;
pub mod color;
mod color_cube;
mod color_modes;
pub mod color_spaces;
pub mod comps;
pub mod curve;
mod curve_draw;
pub mod curve_keys;
mod curve_pencil;
pub mod dock;
mod dots;
pub mod dynamic_text;
mod fill;
pub(crate) mod fill_controls;
pub mod filter;
mod font_picker;
pub(crate) mod fx_controls;
mod glyphs;
pub mod gradient_editor;
mod gradient_noise;
mod gradient_stops;
pub mod gradient_swatch;
mod gradients;
pub mod histogram;
pub mod histogram_state;
mod history;
mod hue_bar;
pub mod info_panel;
mod layer_props;
pub mod layers;
mod levels;
mod look_tiles;
mod map_editor;
mod mask_controls;
mod measure;
pub mod menus;
pub use menus::PanelItem;
pub mod named;
mod navigator;
pub mod notes;
mod paragraph;
mod path_numbers;
mod path_rows;
mod paths;
mod patterns;
mod properties;
pub mod quick_actions;
pub mod recent_colors;
pub mod reveal;
mod seen;
mod shape_props;
pub mod shapes;
pub mod sheets;
mod smart_controls;
pub mod styles;
mod swatches;
pub mod text;
pub(crate) mod text_features;
mod text_path;
pub mod timeline;
pub mod tool_presets;
mod transform_props;
pub mod type_fields;
mod type_styles;
pub mod vector;

pub use font_picker::set_preview as set_font_preview;

use egui::Ui;

use crate::app::PhotogonApp;
use crate::workspace::layout::PanelId;

/// A panel may not change the document while a preview is on screen. The
/// Gradients panel is the exception while a gradient waits on the canvas.
pub fn locked(app: &PhotogonApp, id: PanelId) -> bool {
    let locked = app.preview.is_some();
    match id {
        PanelId::Gradients => locked && app.gradient.is_none(),
        _ => locked,
    }
}

/// Draws what is inside one panel.
pub fn body(app: &mut PhotogonApp, ui: &mut Ui, id: PanelId) {
    use PanelId as P;
    match id {
        P::Layers => layers::show(app, ui),
        P::Adjustments => adjustments::show(app, ui),
        P::Brushes => brushes::show(app, ui),
        P::Styles => styles::show(app, ui),
        P::Shapes => shapes::show(app, ui),
        P::ToolPresets => tool_presets::show(app, ui),
        P::Notes => notes::show(app, ui),
        P::Actions => actions::show(app, ui),
        P::Timeline => timeline::show(app, ui),
        P::Channels => channels::show(app, ui),
        P::LayerComps => comps::show(app, ui),
        P::Properties => properties::show(app, ui),
        P::Character => character::show(app, ui),
        P::Paragraph => paragraph::show(app, ui),
        P::Glyphs => glyphs::show(app, ui),
        P::TypeStyles => type_styles::show(app, ui),
        P::Paths => paths::show(app, ui),
        P::BrushSettings => brush_settings::show(app, ui),
        P::CloneSource => clone_source::show(app, ui),
        P::Measurements => measure::show(app, ui),
        P::Gradients => gradients::show(app, ui),
        P::Patterns => patterns::show(app, ui),
        P::Colour => color::show(app, ui),
        P::Swatches => swatches::show(app, ui),
        P::History => history::show(app, ui),
        P::Navigator => navigator::show(app, ui),
        P::Info => info_panel::show(app, ui),
        P::Histogram => histogram::show(app, ui),
    }
}
