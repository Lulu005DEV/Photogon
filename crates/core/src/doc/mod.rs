//! The document model.

mod advanced;
mod animation;
mod arrange;
mod artboard;
mod artboard_nest;
mod artboard_place;
mod background;
mod channels;
mod clip_refs;
mod clipboard;
mod comps;
mod depth;
mod effects;
mod extras;
mod fill_layer;
mod fit;
mod fit_math;
mod frame;
mod frame_fill;
mod frame_move;
mod group;
mod guides;
mod info;
pub mod kept;
mod layer;
mod locks;
mod marks;
mod mask;
pub(crate) mod mask_soft;
mod matting;
mod merge;
mod one_channel;
mod ops;
mod order;
mod path;
mod path_edit;
mod profile;
mod recolor;
mod resting;
mod shape_spec;
mod sheet_ink;
mod smart;
mod smart_bend;
mod smart_contents;
mod smart_edit;
mod smart_filter;
mod smart_layers;
mod smart_link;
mod smart_mask;
mod smart_place;
mod smart_put;
mod smart_render;
mod smart_styled;
mod spec;
mod stamp;
mod text_dynamic;
mod text_edit;
mod text_format;
mod text_fx;
mod text_style;
mod tidy;
mod tidy_names;
mod tree;
mod variables;
mod vector_mask;

pub use advanced::{Advanced, BlendIf, BlendRange, Knockout};
pub use animation::{
    DEFAULT_DELAY_MS, Frame, FrameLayer, MAX_DELAY_MS, MAX_FRAMES, MAX_TWEEN, MIN_DELAY_MS,
    Timeline,
};
pub use arrange::{Align, Distribute};
pub use artboard::Artboard;
pub use artboard_place::Side;
pub use channels::{Channel, ChannelId, ChannelKind};
pub use clipboard::LayerClip;
pub use comps::{CompState, LayerComp};
pub use effects::{
    Bevel, BevelStyle, BevelTechnique, BevelTexture, CONTOUR_PRESETS, ColorOverlay, Contour,
    DropShadow, Glow, GlowSource, GlowTechnique, GradientOverlay, InnerGlow, InnerShadow,
    LayerEffects, MAX_EFFECT, OuterGlow, Outline, PatternOverlay, Satin, Shadow, StrokeFill,
    StrokePosition,
};
pub use extras::{Extras, Light};
pub use fit::fit_stroke;
pub use frame::{FramePart, PicFrame};
pub use guides::{Guide, Orientation};
pub use info::{DEFAULT_DPI, DocInfo, Metadata};
pub use layer::{Layer, LayerId, LayerKind, LayerProps};
pub use locks::{LABEL_COLORS, LABEL_NAMES, Locks};
pub use marks::{MAX_SAMPLERS, Marks, Note, Ruler, Slice, SliceFormat};
pub use mask::{MaskStart, add_mask, apply_mask, invert_mask, move_mask, remove_mask, set_mask};
pub use mask_soft::MAX_FEATHER;
pub use matting::MAX_FRINGE;
pub use path::{Anchor, PenPath, Point, SubPath};
pub use path_edit::Near;
pub use recolor::recolor_8bit;
pub use shape_spec::{
    Arrowheads, CombineOp, LineCap, LineJoin, PathCmd, ShapeKind, ShapePart, ShapeSpec,
    StrokeAlign, StrokeStyle,
};
pub use sheet_ink::SheetInk;
pub use smart::{SmartSpec, Source};
pub use smart_bend::Bend;
pub use smart_filter::{FilterMask, SmartFilter, SmartWork};
pub use smart_link::{Link, LinkState};
pub use spec::{AntiAlias, IDENTITY, Matrix, TextAlign, TextSpec};
pub use text_dynamic::{Dynamic, DynamicShape, LineSide};
pub use text_fx::{TextPath, TextWarp, WarpStyle};
pub use text_style::{AutoKern, Caps, CharStyle, ParaStyle, Script, StyleRun};
pub use tidy::Rename;
pub use tidy_names::color_name;
pub use tree::Row;
pub use variables::{Bind, Binding, DataSet, Variables};
pub use vector_mask::VectorMask;
pub(crate) use vector_mask::both;

use std::collections::BTreeMap;

use crate::color::Rgba8;
use crate::depth::{Depth, Px};
use crate::geom::IRect;
use crate::tile::Plane;

/// Largest canvas edge the editor accepts.
pub const MAX_EDGE: u32 = 30_000;

/// A layered image. Cloning shares all tiles, so snapshots are cheap.
#[derive(Clone, Debug)]
pub struct Document {
    pub width: u32,
    pub height: u32,
    /// Bits per channel. Layers are stored at this depth.
    pub depth: Depth,
    /// Print resolution, photo metadata and colour profile.
    pub info: DocInfo,
    pub(crate) layers: BTreeMap<LayerId, Layer>,
    /// Top-level layers, bottom first.
    pub(crate) root: Vec<LayerId>,
    pub active: Option<LayerId>,
    /// Editing is limited to this mask when present (0 none, 255 full).
    pub selection: Option<Plane<u8>>,
    /// Saved Pen tool paths.
    pub paths: Vec<PenPath>,
    /// Alpha and spot channels.
    pub(crate) channels: Vec<Channel>,
    /// Shared light, defined patterns and layer comps.
    pub extras: Extras,
    pub(crate) next_id: u64,
    pub(crate) next_channel: u64,
    /// The colour Delete, Cut and moved pixels leave on the Background layer.
    /// The app keeps it equal to its background colour; it is not saved.
    pub paper: Rgba8,
}

impl Document {
    /// An empty canvas with no layers.
    pub fn empty(width: u32, height: u32) -> Self {
        Self {
            width: width.clamp(1, MAX_EDGE),
            height: height.clamp(1, MAX_EDGE),
            depth: Depth::Eight,
            info: DocInfo::default(),
            layers: BTreeMap::new(),
            root: Vec::new(),
            active: None,
            selection: None,
            paths: Vec::new(),
            channels: Vec::new(),
            extras: Extras::default(),
            next_id: 1,
            next_channel: 1,
            paper: [255; 4],
        }
    }

    /// A canvas with one layer, optionally filled with a background colour.
    pub fn new(width: u32, height: u32, background: Option<[u8; 4]>) -> Self {
        let mut doc = Self::empty(width, height);
        let name = if background.is_some() {
            "Background"
        } else {
            "Layer 1"
        };
        let mut layer = Layer::raster(doc.allocate_id(), name);
        if let Some(color) = background {
            let canvas = doc.canvas();
            let color: Px = color.map(|v| f32::from(v) / 255.0);
            layer.pixels.write_rect(canvas, &vec![color; canvas.area()]);
        }
        doc.insert_top(layer);
        doc
    }

    pub fn canvas(&self) -> IRect {
        IRect::new(0, 0, self.width as i32, self.height as i32)
    }

    /// Becomes a copy of `other`, but never reuses a layer number this
    /// document has handed out, because undo may still bring such a layer back.
    pub fn restore_from(&mut self, other: &Document) {
        let (next, channel) = (
            self.next_id.max(other.next_id),
            self.next_channel.max(other.next_channel),
        );
        let paper = self.paper;
        *self = other.clone();
        self.paper = paper;
        self.next_id = next;
        self.next_channel = channel;
    }

    pub fn allocate_id(&mut self) -> LayerId {
        let id = LayerId(self.next_id);
        self.next_id += 1;
        id
    }

    pub fn layer(&self, id: LayerId) -> Option<&Layer> {
        self.layers.get(&id)
    }

    pub fn layer_mut(&mut self, id: LayerId) -> Option<&mut Layer> {
        self.layers.get_mut(&id)
    }

    pub fn layers(&self) -> impl Iterator<Item = &Layer> {
        self.layers.values()
    }

    pub fn layer_count(&self) -> usize {
        self.layers.len()
    }

    pub fn root(&self) -> &[LayerId] {
        &self.root
    }

    pub fn active_layer(&self) -> Option<&Layer> {
        self.active.and_then(|id| self.layers.get(&id))
    }

    pub fn active_layer_mut(&mut self) -> Option<&mut Layer> {
        let id = self.active?;
        self.layers.get_mut(&id)
    }
}
