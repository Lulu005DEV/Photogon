//! Every action reachable from menus, shortcuts and buttons.

#[macro_use]
mod macros;
#[macro_use]
mod table_more;
#[macro_use]
mod families_more;
#[macro_use]
mod families_layers;
#[macro_use]
mod families;
pub mod adjusting;
mod arrange;
mod artboards;
mod automate;
mod background;
mod blend_keys;
mod brush_tip;
mod channels;
mod colour;
mod composite;
pub mod dynamic_text;
mod edit;
mod effects;
mod effects_more;
mod enabled;
pub mod exact;
mod extra;
mod file_more;
mod fills;
mod frames;
pub mod fx;
pub mod gate;
mod guides;
mod held;
mod image;
mod in_channel;
mod info;
mod interface;
mod keyed;
mod layer;
mod layer_more;
mod leaving;
mod looks;
mod mask_more;
mod mode;
mod panels;
mod paste;
mod pattern_tile;
pub mod pixels_first;
pub mod reasons;
mod recolor_layer;
mod run;
pub mod select_more;
mod selection;
mod shapes;
mod shortcuts;
pub mod smart;
mod stack;
mod styles;
mod table;
pub(crate) mod tidying;
mod transforms;
mod typing;
mod vector_mask;

pub use composite::can_style;
pub use guides::is_on;
pub use info::lines as file_info_lines;
pub use interface::scaled;
pub use mode::depth_of;
pub use panels::panel_of;
pub use paste::{clip_to_place, paste_image, system_image};
pub use shortcuts::handle_shortcuts;
pub use table::Command;
pub use typing::attach_text;
