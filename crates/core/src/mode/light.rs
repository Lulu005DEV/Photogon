//! 32-bit pictures hold amounts of light, the others numbers that are closer to
//! what eyes make of it. From one to the other and back.

use super::between::whole;
use crate::depth::Depth;
use crate::doc::Document;
use crate::rows::map;
use crate::tile::Sheet;
use crate::transfer::{decode_pixel, encode_pixel};

impl Document {
    /// Makes the numbers amounts of light, at 32 bits.
    pub fn become_light(&mut self) {
        if self.is_light() {
            return;
        }
        let mut store = self.store();
        store.depth = Depth::Float;
        self.turn_pixels(store, |px| {
            whole(map(px, |p| decode_pixel(Sheet::Colors.view(*p))))
        });
        (self.depth, self.info.linear) = (Depth::Float, true);
    }

    /// The other way, into any depth.
    pub(crate) fn leave_light(&mut self, depth: Depth) {
        if !self.is_light() {
            return;
        }
        let mut store = self.store();
        store.depth = depth;
        self.turn_pixels(store, |px| {
            whole(map(px, |p| encode_pixel(Sheet::Colors.view(*p))))
        });
        (self.depth, self.info.linear) = (depth, false);
    }

    /// Does `work`, which changes colors all over the picture, on the numbers
    /// people know.
    pub(crate) fn out_of_light<R>(&mut self, work: impl FnOnce(&mut Self) -> R) -> R {
        let light = self.is_light();
        self.leave_light(Depth::Float);
        let out = work(self);
        if light && self.depth == Depth::Float {
            self.become_light();
        }
        out
    }
}
