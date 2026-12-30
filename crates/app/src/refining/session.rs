//! What is being refined: the selection, where the Refine Edge Brush went,
//! and what the workspace shows of them.

use std::sync::Arc;

use egui::TextureHandle;
use photogon_core::composite::render_look;
use photogon_core::segment::{Fitted, Image};
use photogon_core::select::SelectOp;
use photogon_core::{Document, LayerId, LayerKind};

use super::strokes::Stroke;
use super::work::reduced;
use super::{Brushing, Prefs};
use crate::canvas::ants::Ants;

/// The longest side of the preview. Larger pictures are previewed smaller
/// and worked out in full on OK.
const PREVIEW: usize = 2048;

/// The two masks that strokes change, as they were at one moment.
#[derive(Clone)]
pub struct Moment {
    /// The selection before any fitting, over the whole canvas.
    pub base: Arc<Vec<u8>>,
    /// Where the Refine Edge Brush went.
    pub brushed: Arc<Vec<u8>>,
}

pub struct Session {
    pub(super) tab: u64,
    /// The document as it was, for looking at all its layers.
    pub(super) doc: Document,
    pub(super) w: usize,
    pub(super) h: usize,
    /// What the tools and the fit look at, in full.
    pub(super) image: Arc<Image>,
    /// The same reduced for the preview, and by how much.
    pub(super) small: Arc<Image>,
    pub(super) factor: usize,
    /// The layers below at preview size, straight colors.
    pub(super) below: Arc<Vec<[f32; 4]>>,
    /// The layer shown by itself, if the picture has others.
    pub(super) alone: Option<LayerId>,
    pub(super) original: Arc<Vec<u8>>,
    pub now: Moment,
    past: Vec<Moment>,
    future: Vec<Moment>,
    pub prefs: Prefs,
    pub tool: Brushing,
    pub size: f32,
    pub hardness: f32,
    /// The buttons in the bar: strokes take away instead of adding.
    pub taking: bool,
    pub all_layers: bool,
    pub show_edge: bool,
    pub show_original: bool,
    pub stroke: Option<Stroke>,
    pub(super) pressed: bool,
    pub(super) fitted: Option<Fitted>,
    /// The preview has to be worked out again; it is being worked out.
    pub(super) stale: bool,
    pub(super) running: bool,
    /// The picture over the canvas has to be made again.
    pub(super) redraw: bool,
    pub(super) texture: Option<TextureHandle>,
    pub(super) ants: Ants,
}

/// What shows once the active layer and all above it are gone.
fn beneath(doc: &Document) -> Document {
    let mut doc = doc.clone();
    for row in doc.all_rows() {
        if let Some(layer) = doc.layer_mut(row.id)
            && !layer.is_group()
        {
            layer.props.visible = false;
        }
        if Some(row.id) == doc.active {
            break;
        }
    }
    doc
}

impl Session {
    /// Reads the picture; slow for a large one.
    pub(super) fn prepare(tab: u64, doc: Document, on_mask: bool, prefs: Prefs) -> Self {
        let canvas = doc.canvas();
        let (w, h) = (canvas.w as usize, canvas.h as usize);
        let layer = doc.active_layer().filter(|l| !l.pixel_bounds().is_empty());
        let own_mask = layer
            .filter(|_| on_mask || doc.selection.is_none())
            .and_then(|l| l.mask_values(Some(canvas), canvas));
        let start = match (&doc.selection, own_mask) {
            (_, Some(mask)) if on_mask => mask,
            (Some(s), _) => s.read_rect(canvas),
            (None, Some(mask)) => mask,
            (None, None) => vec![0; w * h],
        };
        let alone = layer
            .filter(|l| !matches!(l.props.kind, LayerKind::Adjustment(_)))
            .map(|l| l.id)
            .filter(|_| doc.layer_count() > 1);
        let image = if alone.is_some() {
            Image::from_active(&doc, canvas)
        } else {
            Image::from_doc(&doc, canvas)
        };
        let (small, factor) = image.reduced(PREVIEW);
        let below = render_look(&beneath(&doc), canvas);
        let below = (0..small.w * small.h)
            .map(|i| {
                let (x, y) = ((i % small.w) * factor, (i / small.w) * factor);
                below[y.min(h - 1) * w + x.min(w - 1)]
            })
            .collect();
        let start = Arc::new(start);
        Self {
            tab,
            w,
            h,
            image: Arc::new(image),
            small: Arc::new(small),
            factor,
            below: Arc::new(below),
            alone,
            original: start.clone(),
            now: Moment {
                base: start,
                brushed: Arc::new(vec![0; w * h]),
            },
            doc,
            past: Vec::new(),
            future: Vec::new(),
            prefs,
            tool: Brushing::default(),
            size: 40.0,
            hardness: 1.0,
            taking: false,
            all_layers: false,
            show_edge: false,
            show_original: false,
            stroke: None,
            pressed: false,
            fitted: None,
            stale: true,
            running: false,
            redraw: true,
            texture: None,
            ants: Ants::default(),
        }
    }

    pub fn changed(&mut self) {
        self.stale = true;
    }

    pub(super) fn small_size(&self) -> (usize, usize) {
        (self.small.w, self.small.h)
    }

    /// Files the masks as they are, to come back to.
    fn remember(&mut self) {
        self.past.push(self.now.clone());
        if self.past.len() > 30 {
            self.past.remove(0);
        }
        self.future.clear();
        self.stale = true;
    }

    pub fn undo(&mut self) {
        if let Some(before) = self.past.pop() {
            self.future.push(std::mem::replace(&mut self.now, before));
            self.stale = true;
        }
    }

    pub fn redo(&mut self) {
        if let Some(after) = self.future.pop() {
            self.past.push(std::mem::replace(&mut self.now, after));
            self.stale = true;
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    /// Changes the selection as one step.
    pub fn edit_base(&mut self, change: impl FnOnce(&mut Vec<u8>)) {
        self.remember();
        change(Arc::make_mut(&mut self.now.base));
    }

    /// Changes where the edge is to be found, as one step.
    pub fn edit_brushed(&mut self, change: impl FnOnce(&mut Vec<u8>)) {
        self.remember();
        change(Arc::make_mut(&mut self.now.brushed));
    }

    /// Joins `shape` to the selection.
    pub fn combine(&mut self, op: SelectOp, shape: &[u8]) {
        self.edit_base(|base| {
            for (b, &s) in base.iter_mut().zip(shape) {
                *b = match op {
                    SelectOp::Replace => s,
                    SelectOp::Add => (*b).max(s),
                    SelectOp::Subtract => (*b).min(255 - s),
                    SelectOp::Intersect => (*b).min(s),
                };
            }
        });
    }

    /// The original selection at the preview's size.
    pub(super) fn original_small(&self) -> Vec<u8> {
        reduced(&self.original, self.w, self.h, self.factor)
    }
}
