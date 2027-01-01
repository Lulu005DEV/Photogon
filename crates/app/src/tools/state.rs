//! What the tools remember: the current one, its settings, and whatever is
//! half done on the canvas.

use egui::Key;
use photogon_core::paint::Stroke;
use photogon_core::select::SelectOp;

use super::{Options, SelectDrag, TextSession, Tool};
use super::{
    adjust_brush, brush_drag, brush_picker, carry, crop, gradient_link, held, magnetic, marking,
    moving, pen, perspective, quick, slicing, sources,
};

pub struct Tools {
    pub current: Tool,
    pub options: Options,
    /// A drag with the current tool is in progress.
    pub pressed: bool,
    /// Where the drag began, in document pixels.
    pub anchor: (f32, f32),
    /// Where the pointer was at the last event of the drag.
    pub(crate) last_at: (f32, f32),
    /// Latest pointer position over the canvas.
    pub hover: Option<(f32, f32)>,
    pub stroke: Option<Stroke>,
    /// The same stroke for the recording, while one is on.
    pub(crate) traced: Option<photogon_core::automate::Brushed>,
    /// A Smudge stroke being drawn.
    pub smear: Option<photogon_core::paint::Smear>,
    /// A Mixer Brush stroke being drawn, and the paint on that brush.
    pub mixer: Option<photogon_core::paint::Mixer>,
    pub wells: Option<super::mixing::Loaded>,
    /// How much of an erodible point has worn off.
    pub wear: f32,
    /// The tool to go back to when the pen's eraser end is turned away.
    pub(crate) turned_from: Option<Tool>,
    /// An Art History Brush stroke being drawn.
    pub art: Option<photogon_core::paint::ArtStroke>,
    /// ` is held: the Brush and the Pencil rub out with their own tip.
    pub erasing: bool,
    /// Counts strokes, to seed each stroke's jitter differently.
    pub seed: u32,
    /// The pictures the brush draws with (sampled tip, texture, second tip).
    pub images: photogon_core::paint::BrushImages,
    /// The tool `images` belong to, and what the others have put by.
    pub(crate) held_by: Tool,
    pub(crate) held: std::collections::HashMap<&'static str, held::Held>,
    /// The gradient fill layer the Gradient tool is working on, and where a
    /// drag for a new one began.
    pub gradient_link: Option<gradient_link::Link>,
    pub(crate) gradient_start: Option<(f32, f32)>,
    /// The brush picker, where it is open.
    pub picker: Option<brush_picker::Picker>,
    /// Alt and the right button are changing the brush's size and hardness.
    pub resizing: Option<brush_drag::Resize>,
    /// The foreground colour before the Eyedropper was pressed.
    pub sampled_from: Option<photogon_core::Rgba8>,
    /// End of the previous stroke, for Shift-click straight lines.
    pub last_stroke_end: Option<(f32, f32)>,
    /// The end of a text's line being dragged.
    pub text_line: Option<super::text_line::Held>,
    /// What the Frame and Artboard tools are dragging.
    pub framing: super::framing::Framing,
    pub boarding: super::boarding::Boarding,
    /// Movement already applied by the Move tool.
    pub moved: (i32, i32),
    /// What the Move tool's current drag is moving.
    pub move_mode: moving::Mode,
    /// The drag in progress started as a Ctrl-drag with another tool.
    pub temp_move: bool,
    pub crop: Option<crop::CropBox>,
    /// The picture that box is for, and how big it was.
    pub crop_of: Option<(u64, (u32, u32))>,
    /// What Remove and the Spot Healing Brush are to take away.
    pub marked: Option<super::marked::Marked>,
    /// The corners of a Perspective Crop being set up.
    pub corners: Option<perspective::Corners>,
    /// A marquee being dragged.
    pub select: Option<SelectDrag>,
    /// Corners of the lasso path being drawn.
    pub points: Vec<(f32, f32)>,
    pub path_op: SelectOp,
    /// Magnetic Lasso outline being drawn.
    pub magnetic: Option<magnetic::Session>,
    /// Quick Selection or Selection Brush stroke being drawn.
    pub quick: Option<quick::Stroke>,
    /// Adjustment Brush stroke being drawn.
    pub adjust: Option<adjust_brush::Session>,
    /// Text being typed.
    pub text: Option<TextSession>,
    /// A menu or list was open when the frame began, so Esc and Enter are its.
    pub listing: bool,
    /// A box or a window had the keyboard when the last frame ended, so the
    /// Enter or Esc that closes it is not for the text on the canvas.
    pub elsewhere: bool,
    /// Shape layer being dragged out.
    pub shape_layer: Option<photogon_core::LayerId>,
    /// The shape layer's description before a combine drag began, and its offset.
    pub shape_base: Option<(photogon_core::doc::ShapeSpec, (i32, i32))>,
    /// The layer that was active before the shape's own layer was made.
    pub shape_under: Option<photogon_core::LayerId>,
    /// Path mode: how many subpaths the path had before the drag.
    pub shape_kept: Option<usize>,
    /// A part of a shape being moved with Path Selection.
    pub shape_carried: Option<super::shape_pick::Carried>,
    /// Ctrl with a Pen tool: this drag is Direct Selection's.
    pub temp_direct: bool,
    /// A handle of the active shape that is being dragged.
    pub shape_grab: Option<super::shape_handles::Grab>,
    /// Width and height of the shape being dragged out.
    pub drawn: Option<(f32, f32)>,
    /// The places the clone stamp and healing brush copy from.
    pub sources: sources::CloneSources,
    /// Distance from brush to source, kept between aligned strokes.
    pub clone_offset: Option<(i32, i32)>,
    /// Where the brush began, for scaling and turning the copy around it.
    pub clone_anchor: (f32, f32),
    pub pen: pen::PenState,
    /// An outlined area being dragged by Patch or Content-Aware Move.
    pub carrying: Option<carry::Carry>,
    /// The slice tools: the selected slice and the drag in progress.
    pub slicing: slicing::Slicing,
    /// The measuring tools: the chosen note and the drag in progress.
    pub marking: marking::Marking,
    /// The tool last chosen in each letter's group, so the letter returns to it.
    pub last_in_group: std::collections::HashMap<Key, Tool>,
    /// A press that a handle of the transform box took and did not need.
    pub handed_back: Option<super::Pointer>,
    /// A tool in use for as long as its letter is down.
    pub spring: Option<super::more_keys::Spring>,
    /// Caps Lock is on, as far as Photogon knows.
    pub caps: bool,
    /// The number key pressed last, for a second digit right after it.
    pub digit: Option<super::habits::Digit>,
}

impl Default for Tools {
    fn default() -> Self {
        Self {
            current: Tool::Move,
            options: Options::default(),
            pressed: false,
            anchor: (0.0, 0.0),
            last_at: (0.0, 0.0),
            hover: None,
            stroke: None,
            traced: None,
            smear: None,
            mixer: None,
            wells: None,
            wear: 0.0,
            turned_from: None,
            art: None,
            seed: 0,
            erasing: false,
            images: photogon_core::paint::BrushImages::default(),
            held_by: Tool::Brush,
            held: std::collections::HashMap::new(),
            gradient_link: None,
            gradient_start: None,
            picker: None,
            resizing: None,
            sampled_from: None,
            last_stroke_end: None,
            text_line: None,
            framing: Default::default(),
            boarding: Default::default(),
            moved: (0, 0),
            move_mode: moving::Mode::default(),
            temp_move: false,
            crop: None,
            crop_of: None,
            corners: None,
            marked: None,
            select: None,
            points: Vec::new(),
            path_op: SelectOp::Replace,
            magnetic: None,
            quick: None,
            adjust: None,
            text: None,
            listing: false,
            elsewhere: false,
            shape_layer: None,
            shape_base: None,
            shape_under: None,
            shape_kept: None,
            shape_grab: None,
            shape_carried: None,
            temp_direct: false,
            drawn: None,
            sources: sources::CloneSources::default(),
            clone_offset: None,
            clone_anchor: (0.0, 0.0),
            pen: pen::PenState::default(),
            carrying: None,
            slicing: slicing::Slicing::default(),
            marking: marking::Marking::default(),
            last_in_group: std::collections::HashMap::new(),
            handed_back: None,
            spring: None,
            caps: false,
            digit: None,
        }
    }
}
