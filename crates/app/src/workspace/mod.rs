//! Interface state that belongs to no document: guides being dragged, what
//! snapping last caught, and (as the phase goes on) the panel layout, screen
//! mode and the like. Photogon-wide settings live in `settings`; this is what
//! a running window needs between frames.

pub mod carry_over;
pub mod dragging;
#[cfg(test)]
mod dragging_tests;
pub mod heights;
pub mod layout;
mod layout_close;
pub mod layout_old;
pub mod layout_ops;
mod layout_parts;
#[cfg(test)]
mod layout_tests;
mod layout_tidy;
mod ops;
pub mod panel_id;
pub mod presets;
#[cfg(test)]
mod presets_tests;
pub mod screen;
pub mod snap;
pub mod window_ops;
pub mod windows;

use crate::canvas::guide_drag::Drag;

#[derive(Default)]
pub struct Workspace {
    /// A guide being pulled out of a ruler, or an existing one being moved.
    pub guide_drag: Option<Drag>,
    pub snap: snap::State,
    /// The tab or group being dragged, and where everything was drawn.
    pub panel_drag: Option<layout_ops::Dragged>,
    pub geometry: dragging::Geometry,
    /// Where the right button asked which layers are under it.
    pub layers_at: Option<(f32, f32)>,
    /// The right button was pressed beside the picture.
    pub beside_picture: bool,
    pub task_bar: crate::canvas::task_bar::Moved,
    /// The document tab that dragged layers are held over, and since when.
    pub waiting_tab: Option<(u64, f64)>,
    /// Where the pointer was when a tab or a grip was let go; handled at the
    /// end of the frame, when every column has said where it is.
    pub dropped: Option<egui::Pos2>,
    /// The panel of an icon column that is open beside it.
    pub flyout: Option<layout::PanelId>,
    /// The panel used last; its group's tab stands out.
    pub focused_panel: Option<layout::PanelId>,
    /// The height the panel being drawn has for its contents, in points.
    pub room: f32,
    /// Colours the Info panel last read.
    pub info: crate::panels::info_panel::Sample,
    /// What the Histogram panel is showing and counting.
    pub histogram: crate::panels::histogram_state::State,
    pub screen: screen::Screen,
    pub windows: windows::Windows,
    /// Quick Compare: the picture as it was opened beside the current one.
    pub compare: Option<crate::canvas::compare::Compare>,
    /// The action recorder and the Actions panel.
    pub automation: crate::automate::Automation,
    /// The Timeline panel: the frame chosen, playing, and small pictures.
    pub timeline: crate::panels::timeline::State,
    /// What the Styles and Shapes panels have drawn and chosen.
    pub styles: crate::panels::styles::StylesPanel,
    pub shapes: crate::panels::shapes::ShapesPanel,
    /// The preset last chosen in Tool Presets.
    pub tool_preset: Option<(crate::tools::Tool, String)>,
    /// What the history log has written so far.
    pub history_log: crate::history_log::HistoryLog,
    /// A panel that was just brought to the front. Its column scrolls to it
    /// once, in case the column is too full to show every group.
    pub scroll_to_panel: Option<layout::PanelId>,
}
