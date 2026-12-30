//! A brush stroke in progress. Coverage builds up in its own plane and the
//! layer is recomposed from its pre-stroke pixels, so stroke opacity is even.

use super::dab::Dabber;
use super::mask::can_paint_mask;
use super::mask_image::{BrushImages, Mask};
use super::pen::Pen;
use super::similar::Similar;
use super::special::Tuft;
use super::stroke_kit::{StrokeKit, StrokeMode};
use super::trail::Trail;
use super::{BrushSettings, CloneSource, can_paint};
use crate::color::Rgba8;
use crate::depth::Px;
use crate::doc::{Document, LayerId};
use crate::geom::IRect;
use crate::space::Own;
use crate::tile::{Pixels, Plane};

pub struct Stroke {
    pub(super) layer: LayerId,
    pub(super) mode: StrokeMode,
    pub(super) brush: BrushSettings,
    pub(super) images: BrushImages,
    pub(super) coverage: Plane<u8>,
    /// The colour of each dab, kept only when the colour varies.
    pub(super) tint: Option<Plane<[u8; 3]>>,
    /// Where the second tip of a dual brush has painted.
    pub(super) dual: Option<Plane<u8>>,
    /// Layer pixels before the stroke.
    pub(super) base: Pixels,
    /// What their numbers mean.
    pub(super) own: Own,
    /// The mask before the stroke.
    pub(super) base_mask: Plane<u8>,
    pub(super) dabber: Dabber,
    pub(super) colours: (Rgba8, Rgba8),
    pub(super) carry: f32,
    pub(super) dual_carry: f32,
    /// The line, and the pointer it follows.
    pub(super) trail: Trail,
    /// The state of a tip that changes while it paints.
    pub(super) tuft: Option<Tuft>,
    /// The layer's offset, to turn canvas points into layer points.
    pub(super) offset: (i32, i32),
    /// Colour limit and the colour sampled for it.
    pub(super) similar: Option<(Similar, Option<Px>)>,
    /// Where each dab takes its one colour from.
    pub(super) daubs: Option<Box<CloneSource>>,
    pub(super) seen: Option<Box<Document>>,
    pub(super) gentle: bool,
    /// Where the path has been painted to (the smoothed pointer).
    /// The first dab has been painted.
    pub(super) started: bool,
    /// Everything touched so far, in canvas space.
    pub touched: IRect,
}

impl Stroke {
    /// Starts a stroke with a first dab. `None` if the layer cannot be painted.
    pub fn begin(
        doc: &mut Document,
        layer: LayerId,
        mode: StrokeMode,
        brush: BrushSettings,
        at: (f32, f32),
    ) -> Option<Self> {
        Self::begin_with(doc, layer, mode, brush, StrokeKit::default(), at)
    }

    pub fn begin_with(
        doc: &mut Document,
        layer: LayerId,
        mode: StrokeMode,
        brush: BrushSettings,
        kit: StrokeKit,
        at: (f32, f32),
    ) -> Option<Self> {
        let allowed = match mode {
            StrokeMode::Mask(_) => can_paint_mask(doc, layer),
            StrokeMode::Selection(_) => true,
            _ => can_paint(doc, layer),
        };
        if !allowed {
            return None;
        }
        let base = doc.layer(layer)?.pixels.clone();
        let offset = doc.layer(layer)?.props.offset;
        let base_mask = match mode {
            // No selection means everything on the canvas is selected.
            StrokeMode::Selection(_) => doc
                .selection
                .clone()
                .unwrap_or_else(|| crate::select::everything(doc.canvas())),
            _ => doc.layer(layer)?.edited_mask().cloned().unwrap_or_default(),
        };
        let mut images = kit.images;
        if brush.texture.enabled && images.texture.is_none() {
            images.texture = Some(std::sync::Arc::new(Mask::noise(128, 7)));
        }
        let foreground = match &mode {
            StrokeMode::Paint(c) => *c,
            _ => [0, 0, 0, 255],
        };
        let pen = kit.pen.unwrap_or(Pen::pressed(kit.pressure));
        let mut stroke = Self {
            layer,
            mode,
            brush,
            images,
            coverage: Plane::new(0),
            tint: (brush.colour.is_active() || kit.daubs.is_some()).then(|| Plane::new([0; 3])),
            daubs: kit.daubs,
            dual: brush.dual.enabled.then(|| Plane::new(0)),
            base,
            own: doc.own(),
            base_mask,
            dabber: Dabber::new(brush),
            colours: (foreground, kit.background),
            carry: 0.0,
            dual_carry: 0.0,
            trail: Trail::new(&brush, kit.zoom, pen, at),
            tuft: Tuft::new(&brush, kit.wear),
            offset,
            similar: kit.similar.map(|s| (s, None)),
            seen: kit.seen,
            gentle: kit.gentle,
            started: false,
            touched: IRect::EMPTY,
        };
        // A tip that follows the stroke waits until there is a direction.
        if !brush.dynamics.waits() {
            stroke.first_dab(doc, 0.0);
        }
        Some(stroke)
    }

    pub(super) fn first_dab(&mut self, doc: &mut Document, direction: f32) {
        self.started = true;
        let rect = self.place(doc.canvas(), self.trail.last, direction, self.trail.pen);
        self.compose(doc, rect);
    }

    /// Continues the stroke in a straight line to `to`.
    pub fn line_to(&mut self, doc: &mut Document, to: (f32, f32)) {
        self.line_to_with(doc, to, self.trail.pen);
    }

    /// As `line_to`, with the pen pressure (0 to 1) at the new point.
    pub fn line_to_pressed(&mut self, doc: &mut Document, to: (f32, f32), pressure: f32) {
        let pen = Pen {
            pressure,
            ..self.trail.pen
        };
        self.line_to_with(doc, to, pen);
    }

    /// As `line_to`, with all that the pen tells at the new point.
    pub fn line_to_with(&mut self, doc: &mut Document, to: (f32, f32), pen: Pen) {
        let target = self.trail.follow(to);
        let dirty = self.walk(doc.canvas(), target, pen);
        self.trail.pen = pen;
        self.compose(doc, dirty);
    }

    /// How much of an erodible point has worn off.
    pub fn wear(&self) -> f32 {
        self.tuft.as_ref().map_or(0.0, |t| t.wear)
    }

    /// Airbrush: paint keeps building where the pointer rests. Call it with
    /// the seconds since the last call while the button is down.
    pub fn hold(&mut self, doc: &mut Document, seconds: f32) {
        if !self.brush.build_up || seconds <= 0.0 {
            return;
        }
        let count = ((seconds * 20.0).round() as u32).clamp(1, 20);
        let mut dirty = IRect::EMPTY;
        for _ in 0..count {
            let way = self.trail.heading.unwrap_or(0.0);
            dirty = dirty.union(self.place(doc.canvas(), self.trail.last, way, self.trail.pen));
        }
        self.compose(doc, dirty);
    }

    /// How much of each canvas pixel the stroke has covered so far.
    pub fn coverage(&self) -> &Plane<u8> {
        &self.coverage
    }

    /// True when paint builds up while the pointer is held still.
    pub fn is_airbrush(&self) -> bool {
        self.brush.build_up
    }

    pub fn layer(&self) -> LayerId {
        self.layer
    }

    pub fn mode(&self) -> &StrokeMode {
        &self.mode
    }

    /// Dabs from the last painted point to `to`, where the pen is `pen`.
    pub(super) fn walk(&mut self, canvas: IRect, to: (f32, f32), pen: Pen) -> IRect {
        let (dx, dy) = (to.0 - self.trail.last.0, to.1 - self.trail.last.1);
        let length = dx.hypot(dy);
        if length <= 0.0 {
            return IRect::EMPTY;
        }
        let direction = dy.atan2(dx);
        self.trail.heading = Some(direction);
        let mut dirty = self.dual_along(canvas, self.trail.last, to);
        if !self.started {
            self.started = true;
            dirty = dirty.union(self.place(canvas, self.trail.last, direction, self.trail.pen));
        }
        let step = self.brush.step();
        let mut along = step - self.carry;
        while along <= length {
            let t = along / length;
            let point = (self.trail.last.0 + dx * t, self.trail.last.1 + dy * t);
            let held = self.trail.pen.between(&pen, t);
            dirty = dirty.union(self.place(canvas, point, direction, held));
            along += step;
        }
        self.carry = length - (along - step);
        self.trail.last = to;
        dirty
    }
}
