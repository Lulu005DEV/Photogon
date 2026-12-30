//! Smudge: paint carried along the stroke and left behind.
//! Unlike the other strokes this edits the layer as it goes, because each dab
//! depends on what the one before it left.

use super::mixer::{mix, premultiplied, straight};
use super::{BrushSettings, can_paint, selection_weights};
use crate::blend::BlendMode;
use crate::color::Rgba8;
use crate::depth::Px;
use crate::doc::{Document, LayerId};
use crate::geom::IRect;
use crate::tile::Sheet;

/// How a smear takes up, tops up and leaves paint. Each is 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Carry {
    /// How much of the canvas under the brush the carried paint takes on.
    pub pickup: f32,
    /// How much of the loaded colour is added back at each dab.
    pub refill: f32,
    /// How much of the carried paint is left on the canvas.
    pub deposit: f32,
}

impl Carry {
    /// Smudge: stronger strength drags the same colour further.
    pub fn smudge(strength: f32) -> Self {
        Self {
            pickup: 1.0 - strength.clamp(0.0, 1.0),
            refill: 0.0,
            deposit: 1.0,
        }
    }
}

/// The paint on the brush. In a CMYK picture there are two of these: one
/// for the colors and one for the black.
#[derive(Clone, Default)]
struct Paint {
    loaded: Option<Px>,
    held: Vec<Px>,
}

/// Which of the two goes with the numbers in view.
fn of(doc: &Document) -> usize {
    usize::from(doc.info.sheet == Some(Sheet::Black))
}

pub struct Smear {
    layer: LayerId,
    brush: BrushSettings,
    carry: Carry,
    paint: [Paint; 2],
    side: i32,
    /// Take paint up from every visible layer, not only this one.
    all_layers: bool,
    last: (f32, f32),
    leftover: f32,
    /// Everything changed so far, in canvas space.
    pub touched: IRect,
}

impl Smear {
    /// Starts a smear at `at`. With a colour the brush is loaded with it;
    /// without, it starts by picking up what lies under it (Smudge).
    pub fn begin(
        doc: &mut Document,
        layer: LayerId,
        brush: BrushSettings,
        carry: Carry,
        load: Option<Rgba8>,
        at: (f32, f32),
    ) -> Option<Self> {
        Self::begin_with(doc, layer, brush, carry, load, at, false)
    }

    /// As `begin`; with `all_layers` paint is taken up from the whole
    /// picture and left on this layer.
    pub fn begin_with(
        doc: &mut Document,
        layer: LayerId,
        brush: BrushSettings,
        carry: Carry,
        load: Option<Rgba8>,
        at: (f32, f32),
        all_layers: bool,
    ) -> Option<Self> {
        if !can_paint(doc, layer) {
            return None;
        }
        let side = brush.size.ceil().max(1.0) as i32 + 2;
        let mut smear = Self {
            layer,
            brush,
            carry,
            paint: Default::default(),
            side,
            all_layers,
            last: at,
            leftover: 0.0,
            touched: IRect::EMPTY,
        };
        doc.on_sheets(|doc| {
            smear.paint[of(doc)] = smear.first(doc, load, at);
            smear.dab(doc, at);
        });
        Some(smear)
    }

    /// What the brush carries as it touches down.
    fn first(&self, doc: &Document, load: Option<Rgba8>, at: (f32, f32)) -> Paint {
        let loaded = load.map(|c| premultiplied(doc.own().color(c)));
        let side = self.side;
        let mut held = vec![loaded.unwrap_or([0.0; 4]); (side * side) as usize];
        if loaded.is_none() {
            let (rect, canvas) = (self.square(at), doc.canvas());
            for (i, p) in self.under(doc, rect).iter().enumerate() {
                if canvas.contains(rect.x + i as i32 % side, rect.y + i as i32 / side) {
                    held[i] = premultiplied(*p);
                }
            }
        }
        Paint { loaded, held }
    }

    /// Drags the paint in a straight line to `to`.
    pub fn line_to(&mut self, doc: &mut Document, to: (f32, f32)) {
        let (dx, dy) = (to.0 - self.last.0, to.1 - self.last.1);
        let length = dx.hypot(dy);
        let step = (self.brush.size * 0.1).max(1.0);
        let mut along = step - self.leftover;
        let mut spots = Vec::new();
        while along <= length {
            let t = along / length;
            spots.push((self.last.0 + dx * t, self.last.1 + dy * t));
            along += step;
        }
        if !spots.is_empty() {
            doc.on_sheets(|doc| spots.iter().for_each(|at| self.dab(doc, *at)));
        }
        self.leftover = (length - (along - step)).max(0.0);
        self.last = to;
    }

    fn square(&self, at: (f32, f32)) -> IRect {
        let half = self.side / 2;
        IRect::new(
            at.0.floor() as i32 - half,
            at.1.floor() as i32 - half,
            self.side,
            self.side,
        )
    }

    /// The pixels the brush takes paint up from.
    fn under(&self, doc: &Document, rect: IRect) -> Vec<Px> {
        if self.all_layers {
            return doc.render_from(doc, rect);
        }
        doc.layer(self.layer)
            .map_or_else(|| vec![[0.0; 4]; rect.area()], |l| l.read_canvas(rect))
    }

    fn dab(&mut self, doc: &mut Document, at: (f32, f32)) {
        let rect = self.square(at);
        let canvas = doc.canvas();
        let weights = selection_weights(doc, rect);
        let wider = self.all_layers.then(|| self.under(doc, rect));
        let lay = doc.lay();
        let on_it = &mut self.paint[of(doc)];
        let Some(layer) = doc.layer_mut(self.layer) else {
            return;
        };
        let mut pixels = layer.read_canvas(rect);
        let (cx, cy) = (at.0.floor() as i32, at.1.floor() as i32);
        for (i, px) in pixels.iter_mut().enumerate() {
            let (x, y) = (rect.x + i as i32 % self.side, rect.y + i as i32 / self.side);
            if !canvas.contains(x, y) {
                continue;
            }
            let here = premultiplied(*px);
            let held = &mut on_it.held[i];
            let taken = wider.as_ref().map_or(here, |w| premultiplied(w[i]));
            *held = mix(*held, taken, self.carry.pickup);
            if let Some(paint) = on_it.loaded {
                *held = mix(*held, paint, self.carry.refill);
            }
            let reach = f32::hypot((x - cx) as f32, (y - cy) as f32);
            let share = self.brush.coverage_sized(self.brush.size, reach)
                * self.carry.deposit
                * f32::from(weights[i])
                / 255.0;
            let left = match self.brush.blend {
                BlendMode::Normal => *held,
                mode => premultiplied(lay(*px, straight(*held), mode)),
            };
            *px = straight(mix(here, left, share));
        }
        let inside = rect.intersect(canvas);
        if inside.is_empty() {
            return;
        }
        let rows: Vec<Px> = (inside.y..inside.y + inside.h)
            .flat_map(|y| {
                let from = ((y - rect.y) * self.side + inside.x - rect.x) as usize;
                pixels[from..from + inside.w as usize].to_vec()
            })
            .collect();
        layer.write_painted(inside, &rows);
        self.touched = self.touched.union(inside);
    }
}
