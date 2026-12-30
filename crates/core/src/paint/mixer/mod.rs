//! Mixer Brush: paint from two wells, mixed with what is on the canvas and
//! drying up along the way. It edits the layer as it goes, because each dab
//! depends on what the one before it left.

mod dab;

use serde::{Deserialize, Serialize};

use crate::depth::Px;
use crate::doc::{Document, LayerId};
use crate::geom::IRect;
use crate::paint::dab::Dabber;
use crate::paint::mask_image::BrushImages;
use crate::paint::pen::Pen;
use crate::paint::special::Tuft;
use crate::paint::trail::Trail;
use crate::paint::wells::{Wells, side_of, square};
use crate::paint::{BrushSettings, StrokeKit, can_paint};
use crate::space::{Kind, Own};
use crate::tile::Sheet;

/// How paint is taken up and left, each 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mixing {
    /// How much paint is picked up off the canvas, and how far it is dragged.
    pub wet: f32,
    /// How much paint the reservoir starts with.
    pub load: f32,
    /// How much of the paint comes from the canvas, not from the reservoir.
    pub mix: f32,
    pub flow: f32,
    /// Take paint up from every visible layer, not only this one.
    pub all_layers: bool,
}

impl Default for Mixing {
    fn default() -> Self {
        Self {
            wet: 0.8,
            load: 0.75,
            mix: 0.9,
            flow: 1.0,
            all_layers: false,
        }
    }
}

pub(super) fn premultiplied(p: Px) -> Px {
    [p[0] * p[3], p[1] * p[3], p[2] * p[3], p[3]]
}

pub(super) fn straight(p: Px) -> Px {
    if p[3] <= 1e-6 {
        return [0.0; 4];
    }
    [p[0] / p[3], p[1] / p[3], p[2] / p[3], p[3]]
}

pub(super) fn mix(a: Px, b: Px, t: f32) -> Px {
    [0, 1, 2, 3].map(|k| a[k] + (b[k] - a[k]) * t)
}

/// Where a line has come to, and where the pointer is.
type Ends = ((f32, f32), (f32, f32));

/// A dab ready to be laid.
struct Dab {
    rect: IRect,
    /// How strongly the tip touches each place of it.
    tip: Vec<f32>,
    /// How much of the reservoir is left.
    left: f32,
    rate: f32,
    share: f32,
    flow: f32,
}

pub struct Mixer {
    layer: LayerId,
    brush: BrushSettings,
    images: BrushImages,
    how: Mixing,
    /// In the picture's own values while the stroke lasts.
    wells: Wells,
    /// The same paint's black, in a CMYK picture.
    black: Option<Wells>,
    own: Own,
    dabber: Dabber,
    tuft: Option<Tuft>,
    pub(super) trail: Trail,
    carry: f32,
    /// Everything changed so far, in canvas space.
    pub touched: IRect,
}

impl Mixer {
    /// Starts a stroke at `at` with the paint in `wells`.
    pub fn begin(
        doc: &mut Document,
        layer: LayerId,
        brush: BrushSettings,
        kit: StrokeKit,
        (how, wells): (Mixing, Wells),
        at: (f32, f32),
    ) -> Option<Self> {
        if !can_paint(doc, layer) {
            return None;
        }
        let pen = kit.pen.unwrap_or(Pen::pressed(kit.pressure));
        let mut mixer = Self {
            layer,
            brush,
            images: kit.images,
            how,
            wells: wells.sized(brush.size),
            dabber: Dabber::new(brush),
            tuft: Tuft::new(&brush, kit.wear),
            trail: Trail::new(&brush, kit.zoom, pen, at),
            black: None,
            own: Own::default(),
            carry: 0.0,
            touched: IRect::EMPTY,
        };
        let own = doc.own();
        if !own.is_plain() {
            let on = |sheet| Own {
                sheet,
                ..own.clone()
            };
            mixer.black = matches!(own.kind, Kind::Inks(_))
                .then(|| mixer.wells.turned(|px| on(Sheet::Black).colors(px)));
            mixer.wells = mixer.wells.turned(|px| own.colors(px));
        }
        mixer.own = own;
        let first = mixer.plan(at, pen);
        mixer.put(doc, &[first]);
        Some(mixer)
    }

    /// Goes on in a straight line to `to`.
    pub fn line_to(&mut self, doc: &mut Document, to: (f32, f32), pen: Pen) {
        let to = self.trail.follow(to);
        self.walk(doc, to, pen);
        self.trail.pen = pen;
    }

    /// As for any stroke: the line goes on while the pointer rests.
    pub fn rest(&mut self, doc: &mut Document, seconds: f32) -> bool {
        let to = self.trail.rest(seconds);
        if let Some(to) = to {
            self.walk(doc, to, self.trail.pen);
        }
        to.is_some()
    }

    /// Ends the stroke and hands back the brush as it is now, with how much
    /// of its point has worn off.
    pub fn finish(mut self, doc: &mut Document) -> (Wells, f32) {
        if let Some(to) = self.trail.ending() {
            self.walk(doc, to, self.trail.pen);
        }
        let wear = self.tuft.map_or(0.0, |t| t.wear);
        let own = &self.own;
        let wells = match (&self.black, own.is_plain()) {
            (Some(black), _) => self.wells.printed(black, |px| own.shown_inks(px)),
            (None, false) => self.wells.turned(|px| own.shown(px)),
            (None, true) => self.wells,
        };
        (wells, wear)
    }

    /// Where the line and the pointer are, which a string holds together.
    /// `None` without a string.
    pub fn string(&self) -> Option<Ends> {
        self.trail.string()?;
        Some((self.trail.last, self.trail.raw))
    }

    fn walk(&mut self, doc: &mut Document, to: (f32, f32), pen: Pen) {
        let from = self.trail.last;
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let length = dx.hypot(dy);
        if length <= 0.0 {
            return;
        }
        self.trail.heading = Some(dy.atan2(dx));
        let step = self.brush.step();
        let mut along = step - self.carry;
        let mut dabs = Vec::new();
        // How far the reservoir lasts, in sizes of the brush.
        let load = self.how.load.clamp(0.01, 1.0);
        let lasts = self.brush.size * 40.0 * load / (1.02 - load);
        while along <= length {
            let t = along / length;
            let held = self.trail.pen.between(&pen, t);
            self.wells.used = (self.wells.used + step / lasts).min(1.0);
            dabs.push(self.plan((from.0 + dx * t, from.1 + dy * t), held));
            along += step;
        }
        self.put(doc, &dabs);
        self.carry = length - (along - step);
        self.trail.last = to;
    }

    /// All about one dab but the paint it lays.
    fn plan(&mut self, at: (f32, f32), pen: Pen) -> Dab {
        let (side, brush, d) = (self.wells.side, self.brush, self.brush.dynamics);
        let pen = brush.pose.held(pen);
        let way = self.trail.heading.unwrap_or(0.0);
        let mut dab = self.dabber.next(at, way, pen, ([0; 4], [0; 4]));
        dab.direction = self.trail.heading;
        let wet = self.how.wet.clamp(0.0, 1.0) * self.dabber.driven(&pen, d.wet);
        let share = self.how.mix.clamp(0.0, 1.0) * self.dabber.driven(&pen, d.mix);
        // Without water nothing comes off the canvas.
        let share = share * (wet * 4.0).min(1.0);
        // Many dabs fall on one place, so each does its part of the mixing.
        let part = (brush.step() / brush.size.max(1.0)).min(1.0);
        let share = share.powf(part);
        // Wetter paint stays longer on the brush, so it is dragged further.
        let rate = 1.0 - (0.55 + 0.35 * wet).powf(part * 10.0);
        let flow = self.how.flow.clamp(0.0, 1.0) * dab.flow * dab.opacity;
        debug_assert!(side >= side_of(brush.size));

        let own = self.tuft.as_mut().and_then(|t| t.picture(&brush, &dab));
        let (rect, lay) = (square(at, side), brush.lay(&dab));
        let spots = (0..side * side).map(|i| {
            let spot = (rect.x + i % side, rect.y + i / side);
            let spot = (spot.0 as f32 + 0.5, spot.1 as f32 + 0.5);
            brush.tip_with(&self.images, own.as_ref(), &lay, spot)
        });
        Dab {
            rect,
            tip: spots.collect(),
            left: 1.0 - self.wells.used,
            rate,
            share,
            flow,
        }
    }
}
