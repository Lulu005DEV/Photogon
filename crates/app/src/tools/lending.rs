//! Ctrl lends the Move tool to most others.

use super::{Phase, Pointer, Tool};
use crate::app::PhotogonApp;

/// Whether Ctrl turns this tool into Move for a drag. The others use Ctrl
/// for something of their own.
pub fn lends_move(tool: Tool) -> bool {
    !matches!(
        tool,
        Tool::Move
            | Tool::Hand
            | Tool::RotateView
            | Tool::Zoom
            | Tool::Pen
            | Tool::FreeformPen
            | Tool::CurvaturePen
            | Tool::AddAnchor
            | Tool::DeleteAnchor
            | Tool::ConvertPoint
            | Tool::PathSelect
            | Tool::DirectSelect
            | Tool::Text
            | Tool::TypeMask
            | Tool::VerticalText
            | Tool::VerticalTypeMask
            | Tool::Crop
            | Tool::Artboard
    )
}

/// Holding Ctrl turns most tools into Move for that drag.
pub(super) fn temporary_move(app: &mut PhotogonApp, pointer: Pointer) -> bool {
    if pointer.phase == Phase::Press {
        app.tools.temp_move = pointer.ctrl && lends_move(app.tools.current);
    }
    let active = app.tools.temp_move;
    if pointer.phase == Phase::Release {
        app.tools.temp_move = false;
    }
    active
}
