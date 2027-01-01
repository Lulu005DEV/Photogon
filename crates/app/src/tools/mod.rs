//! Tools: selection of the current tool, their state and pointer handling.

mod adjust_brush;
pub mod bar;
mod bar_brush;
mod bar_pick;
mod bar_select;
pub mod board_parts;
pub mod boarding;
mod box_bar;
mod box_drag;
mod box_view;
pub mod brush_drag;
pub mod brush_picker;
pub mod caps;
mod carry;
mod carry_view;
pub mod crop;
mod crop_bar;
mod crop_box;
mod crop_guides;
pub mod crop_options;
mod crop_view;
pub mod crop_view_move;
mod dispatch;
mod eraser_options;
mod erasers;
pub mod extra_keys;
mod fill;
pub mod floating;
pub mod following;
pub mod frame_hits;
pub mod framing;
pub mod gradient;
mod gradient_apply;
mod gradient_bar;
mod gradient_fill;
mod gradient_link;
mod gradient_types;
mod gradient_view;
pub mod groups;
mod guides;
pub mod habits;
mod held;
mod history_brush;
mod history_options;
pub mod input;
mod keys;
mod kinds;
mod lasso;
mod lending;
mod magnetic;
pub mod marked;
mod marking;
mod marking_bar;
mod marks_view;
mod marquee_style;
pub mod mixing;
pub mod more_keys;
mod move_bar;
mod move_snap;
pub mod moving;
pub mod notes;
mod object;
mod options;
pub mod overlay;
mod painting;
pub mod path_actions;
mod path_hit;
mod path_pick;
pub mod path_place;
mod path_stroke;
pub(crate) mod pattern_bar;
mod pen;
pub mod pen_draw;
mod pen_more;
mod pen_points;
mod pen_start;
pub mod pen_view;
pub mod perspective;
pub mod pick;
pub mod preset_bar;
pub mod quick;
mod red_eye;
mod retouch;
mod rotate_view;
mod sample_ring;
mod screen_sample;
pub use screen_sample::pick_from_desktop;
pub(crate) use shape_grips::SIZES as BOX_HANDLES;
pub use text_line::handles as text_line_handles;
mod selecting;
mod shades;
mod shape_bar;
mod shape_custom;
mod shape_grips;
pub mod shape_handles;
pub mod shape_looks;
mod shape_menus;
mod shape_modes;
pub mod shape_options;
pub mod shape_pick;
mod shape_place;
pub mod shape_stamp;
mod shape_stroke;
pub mod shaping;
mod single_line;
pub mod slicing;
mod slicing_view;
mod source_view;
pub mod sources;
pub(crate) mod spot;
mod state;
mod steps;
pub mod stylus;
mod text;
mod text_line;
mod text_line_path;
pub mod tool_presets;
pub mod tool_presets_old;
#[cfg(test)]
mod tool_presets_tests;
mod touch_up;
mod touch_up_options;
mod tracing;
pub(crate) mod type_bar;
mod view_bar;

pub use dispatch::canvas_input;
pub use eraser_options::EraserMode;
pub use gradient_fill::owns_delete as gradient_owns_delete;
pub use gradient_link::sync as sync_gradient;
pub use input::{Phase, Pointer};
pub use keys::handle_key;
pub use kinds::Tool;
pub use lending::lends_move;
pub use options::Options;
pub use path_place::sync as sync_paths;
pub use pen::uses_paths as pen_uses_paths;
pub use selecting::SelectDrag;
pub(crate) use shades::luma;
pub use state::Tools;
pub use text::format as text_format;
pub use text::shortcuts as text_keys;
pub use text::{
    TextSession, cancel_text, edit_text_layer, editor, finish_text, insert_placeholder,
    insert_text, over_path, spec_of, to_canvas as text_to_canvas, update_text,
};

use egui::Key;

impl Tools {
    /// Selects a tool if it is built.
    pub fn select(&mut self, tool: Tool) {
        if tool.available() && tool != self.current {
            self.current = tool;
            self.reset();
        }
    }

    /// Forgets any half-finished interaction.
    pub fn reset(&mut self) {
        self.pressed = false;
        self.picker = None;
        self.gradient_start = None;
        self.resizing = None;
        self.sampled_from = None;
        self.stroke = None;
        self.smear = None;
        self.art = None;
        self.last_stroke_end = None;
        self.crop = None;
        self.shape_grab = None;
        self.shape_kept = None;
        self.corners = None;
        self.select = None;
        self.points.clear();
        self.magnetic = None;
        self.quick = None;
        self.adjust = None;
        self.carrying = None;
        self.marked = None;
        self.slicing.cancel();
        self.marking.cancel();
        self.pen.release();
    }

    /// A tool letter picks the tool of that group last used (the first at
    /// the start). With Shift it moves on to the next tool in the group.
    pub fn press(&mut self, key: Key, cycle: bool) {
        let group: Vec<Tool> = Tool::ALL
            .iter()
            .copied()
            .filter(|t| t.key() == Some(key) && t.available())
            .collect();
        let here = group.iter().position(|&t| t == self.current);
        let next = match (here, cycle) {
            (Some(_), false) => return,
            (Some(i), true) => group.get((i + 1) % group.len()).copied(),
            (None, _) => self
                .last_in_group
                .get(&key)
                .copied()
                .or(group.first().copied()),
        };
        if let Some(tool) = next {
            self.select(tool);
            self.last_in_group.insert(key, tool);
        }
    }
}
