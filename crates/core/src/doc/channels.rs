//! Alpha and spot channels: extra 8-bit planes that ride with the document.
//! They hold saved selections and masks, and spot channels also stand for an
//! extra printing ink. They never change the picture itself.

use rayon::prelude::*;

use super::Document;
use crate::color::{Rgba8, luma};
use crate::composite::{render_look, render_whole};
use crate::geom::IRect;
use crate::mode::{Plate, plate_values};
use crate::select::{Coverage, SelectOp, apply};
use crate::tile::{Plane, TileCoord, tiles_in};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChannelId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelKind {
    Alpha,
    /// An extra ink. `solidity` is how opaque it looks on screen, 0 to 100.
    Spot {
        color: Rgba8,
        solidity: u8,
    },
}

#[derive(Clone, Debug)]
pub struct Channel {
    pub id: ChannelId,
    pub name: String,
    pub kind: ChannelKind,
    /// Drawn over the picture on screen.
    pub visible: bool,
    /// 255 is full coverage (selected, or full ink).
    pub plane: Plane<u8>,
}

impl PartialEq for Channel {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.name == other.name
            && self.kind == other.kind
            && self.visible == other.visible
            && self.plane.same_as(&other.plane)
    }
}

impl Document {
    pub fn channels(&self) -> &[Channel] {
        &self.channels
    }

    pub fn channel(&self, id: ChannelId) -> Option<&Channel> {
        self.channels.iter().find(|c| c.id == id)
    }

    pub fn channel_mut(&mut self, id: ChannelId) -> Option<&mut Channel> {
        self.channels.iter_mut().find(|c| c.id == id)
    }

    /// Adds a channel holding `plane`. `name` of `None` picks "Alpha 1",
    /// "Spot 1" and so on.
    pub fn add_channel(
        &mut self,
        name: Option<String>,
        kind: ChannelKind,
        plane: Plane<u8>,
    ) -> ChannelId {
        let id = ChannelId(self.next_channel);
        self.next_channel += 1;
        let base = match kind {
            ChannelKind::Alpha => "Alpha",
            ChannelKind::Spot { .. } => "Spot",
        };
        let same = self
            .channels
            .iter()
            .filter(|c| c.kind_name() == base)
            .count();
        self.channels.push(Channel {
            id,
            name: name.unwrap_or_else(|| format!("{base} {}", same + 1)),
            kind,
            // Spot colors are part of what is printed.
            visible: matches!(kind, ChannelKind::Spot { .. }),
            plane,
        });
        id
    }

    pub fn remove_channel(&mut self, id: ChannelId) -> bool {
        let before = self.channels.len();
        self.channels.retain(|c| c.id != id);
        self.channels.len() != before
    }

    pub fn duplicate_channel(&mut self, id: ChannelId) -> Option<ChannelId> {
        let c = self.channel(id)?.clone();
        let name = format!("{} copy", c.name);
        Some(self.add_channel(Some(name), c.kind, c.plane))
    }

    /// What one of the picture's own channels shows, or with `None` how light
    /// the picture is.
    pub fn plate_plane(&self, plate: Option<Plate>) -> Plane<u8> {
        let mut out = Plane::new(0);
        let coords: Vec<TileCoord> = tiles_in(self.canvas()).collect();
        let made: Vec<(IRect, Vec<u8>)> = coords
            .par_iter()
            .map(|c| {
                let rect = c.rect().intersect(self.canvas());
                (rect, self.plate_part(plate, rect))
            })
            .collect();
        for (rect, values) in made {
            out.write_rect(rect, &values);
        }
        out
    }

    /// The same for a part of it.
    pub fn plate_part(&self, plate: Option<Plate>, rect: IRect) -> Vec<u8> {
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        match plate {
            Some(plate) => {
                let values = plate_values(plate, &render_whole(self, rect));
                values.into_iter().map(byte).collect()
            }
            None => {
                let px = render_look(self, rect).into_iter();
                px.map(|p| byte(luma(p[0], p[1], p[2]) * p[3])).collect()
            }
        }
    }

    /// The picture's selection from the values of a channel.
    pub fn select_values(&mut self, plane: &Plane<u8>, op: SelectOp) {
        let rect = self.canvas();
        let data = plane.read_rect(rect);
        apply(self, Coverage { rect, data }, op, 0.0);
    }

    /// Saves the selection to a channel: as a new one (`into` of `None`), or
    /// combined into an existing one with `op`. `None` if nothing is selected.
    pub fn save_selection(&mut self, into: Option<ChannelId>, op: SelectOp) -> Option<ChannelId> {
        let selection = self.selection.clone()?;
        let Some(id) = into else {
            return Some(self.add_channel(None, ChannelKind::Alpha, selection));
        };
        let canvas = self.canvas();
        let incoming = selection.read_rect(canvas);
        let channel = self.channel_mut(id)?;
        let mut index = 0;
        channel.plane.update_rect(canvas, |_, _, old| {
            let new = incoming[index];
            index += 1;
            match op {
                SelectOp::Replace => new,
                SelectOp::Add => old.max(new),
                SelectOp::Subtract => ((u16::from(old) * u16::from(255 - new) + 127) / 255) as u8,
                SelectOp::Intersect => old.min(new),
            }
        });
        channel.plane.prune();
        Some(id)
    }

    /// Makes the channel the selection, or combines it with the current one.
    /// `invert` uses the opposite of what the channel holds.
    pub fn load_selection(&mut self, id: ChannelId, op: SelectOp, invert: bool) -> bool {
        let canvas = self.canvas();
        let Some(channel) = self.channel(id) else {
            return false;
        };
        let mut data = channel.plane.read_rect(canvas);
        if invert {
            data.iter_mut().for_each(|v| *v = 255 - *v);
        }
        apply(self, Coverage { rect: canvas, data }, op, 0.0);
        true
    }

    /// Swaps black and white in a channel.
    pub fn invert_channel(&mut self, id: ChannelId) -> bool {
        let canvas = self.canvas();
        let Some(channel) = self.channel_mut(id) else {
            return false;
        };
        channel.plane.update_rect(canvas, |_, _, v| 255 - v);
        true
    }
}

impl Channel {
    fn kind_name(&self) -> &'static str {
        match self.kind {
            ChannelKind::Alpha => "Alpha",
            ChannelKind::Spot { .. } => "Spot",
        }
    }
}
