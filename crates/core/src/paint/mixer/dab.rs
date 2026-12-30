//! One touch of the Mixer Brush: paint goes up into the brush and down again.

use super::{Dab, Mixer, mix, premultiplied, straight};
use crate::composite::render;
use crate::depth::Px;
use crate::doc::Document;
use crate::paint::selection_weights;
use crate::tile::Sheet;

impl Mixer {
    pub(super) fn put(&mut self, doc: &mut Document, dabs: &[Dab]) {
        if !dabs.is_empty() {
            doc.on_sheets(|doc| dabs.iter().for_each(|d| self.dab(doc, d)));
        }
    }

    fn dab(&mut self, doc: &mut Document, d: &Dab) {
        let (rect, side, canvas) = (d.rect, self.wells.side, doc.canvas());
        let (rate, share, left) = (d.rate, d.share, d.left);
        let weights = selection_weights(doc, rect);
        let wider = self.how.all_layers.then(|| render(doc, rect));
        let wells = match (&mut self.black, doc.info.sheet) {
            (Some(black), Some(Sheet::Black)) => black,
            _ => &mut self.wells,
        };
        let Some(layer) = doc.layer_mut(self.layer) else {
            return;
        };
        let mut pixels = layer.read_canvas(rect);
        for (i, px) in pixels.iter_mut().enumerate() {
            let (x, y) = (rect.x + i as i32 % side, rect.y + i as i32 / side);
            if !canvas.contains(x, y) {
                continue;
            }
            let tip = d.tip[i];
            if tip <= 0.0 {
                continue;
            }
            let here = premultiplied(*px);
            let taken = wider.as_ref().map_or(here, |w| premultiplied(w[i]));
            let pickup = &mut wells.pickup[i];
            // An empty well fills up at once.
            let much = (rate + (1.0 - rate) * (1.0 - pickup[3])).clamp(0.0, 1.0);
            *pickup = mix(*pickup, taken, much * tip.min(1.0));
            let paint = wells.reservoir[i];
            // The first places are dry when half of it is gone.
            let there = ((left * 2.0 - wells.dries[i]) * 3.0).clamp(0.0, 1.0);
            let paint = mix(paint.map(|v| v * there), *pickup, share);
            let cover = tip * d.flow * f32::from(weights[i]) / 255.0;
            let kept = 1.0 - cover * paint[3];
            *px = straight([0, 1, 2, 3].map(|k| here[k] * kept + paint[k] * cover));
        }
        let inside = rect.intersect(canvas);
        if inside.is_empty() {
            return;
        }
        let rows: Vec<Px> = (inside.y..inside.y + inside.h)
            .flat_map(|y| {
                let from = ((y - rect.y) * side + inside.x - rect.x) as usize;
                pixels[from..from + inside.w as usize].to_vec()
            })
            .collect();
        layer.write_painted(inside, &rows);
        self.touched = self.touched.union(inside);
    }
}
