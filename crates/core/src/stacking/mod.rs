//! Several pictures of one scene: loading them into a stack, lining them up
//! and blending them into one picture.

mod align;
mod blend;
mod corners;
mod cover;
mod falloff;
mod fill_edges;
mod focus;
mod hdr;
mod hdr_curve;
mod hdr_mix;
mod load;
mod matching;
mod model;
mod photomerge;
mod roll;
mod roll_taken;
mod seams;
mod small;
mod solving;
mod tones;
mod turn;
mod turn_refine;

pub use align::{AlignError, Projection, auto_align};
pub use blend::{BlendMethod, auto_blend};
pub use hdr::{HdrMerge, Shot, merge_hdr, shots};
pub use load::{StackMode, combine, into_one, load_stack};
pub use photomerge::{Layout, Merge, photomerge};
