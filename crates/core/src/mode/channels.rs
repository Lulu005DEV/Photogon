//! Multichannel: the picture taken apart into sheets, one per channel, and put
//! together again.

use super::between::ink_color;
use super::{ColorMode, ModeRequest};
use crate::doc::{ChannelKind, Document, Layer, SheetInk};
use crate::geom::IRect;
use crate::space::Kind;
use crate::tile::{InkPx, Pixels, Store, tiles_in};

/// One channel to be: its name, its ink and where it is in a pixel.
type Part = (&'static str, SheetInk, usize);

fn ink(color: [u8; 4]) -> SheetInk {
    SheetInk { color, solidity: 0 }
}

/// What the channels of a picture become. RGB's are the opposites of the
/// inks: where there is no red there is cyan.
fn parts(doc: &Document) -> Vec<Part> {
    const NAMES: [&str; 4] = ["Cyan", "Magenta", "Yellow", "Black"];
    match (&doc.info.mode, &doc.own().kind) {
        (ColorMode::Cmyk, Kind::Inks(press)) => (0..4)
            .map(|i| (NAMES[i], ink(ink_color(press, i)), [0, 1, 2, 4][i]))
            .collect(),
        (ColorMode::Lab, _) => ["Alpha 1", "Alpha 2", "Alpha 3"]
            .into_iter()
            .zip(0..)
            .map(|(name, i)| (name, SheetInk::default(), i))
            .collect(),
        (ColorMode::Rgb | ColorMode::Indexed(_), _) => {
            let plain = [[0, 255, 255, 255], [255, 0, 255, 255], [255, 255, 0, 255]];
            (0..3).map(|i| (NAMES[i], ink(plain[i]), i)).collect()
        }
        _ => vec![("Black", SheetInk::default(), 0)],
    }
}

impl Document {
    /// Flattens the picture and makes each of its channels a sheet of its
    /// own. Spot channels become sheets too; alpha channels stay.
    pub(super) fn split_channels(&mut self, notes: &mut Vec<String>) {
        let parts = parts(self);
        let old = self.info.mode.clone();
        self.recolor(|b| old.finish(b));
        if self.layers.len() > 1 {
            notes.push("The layers were flattened.".into());
        }
        let flat = self.flatten_image();
        let Some(whole) = self.layer(flat).map(|l| l.pixels.clone()) else {
            return;
        };
        self.remove(flat);
        self.info.mode = ColorMode::Multichannel;
        (self.info.icc, self.info.typed) = (None, Default::default());
        let store = self.store();
        for (name, ink, at) in parts {
            let mut sheet = Pixels::new(store);
            for c in tiles_in(self.canvas()) {
                let rect = c.rect().intersect(self.canvas());
                let one = |p: &InkPx| [p[at], p[at], p[at], 1.0];
                let block: Vec<_> = whole.read_inks(rect).iter().map(one).collect();
                sheet.write_rect(rect, &block);
            }
            self.add_sheet(name, ink, sheet);
        }
        self.sheets_from_spots(store);
        self.active = self.root.first().copied();
    }

    /// A channel of a Multichannel picture, after the ones it has.
    pub fn add_sheet(&mut self, name: &str, ink: SheetInk, pixels: Pixels) -> crate::LayerId {
        let mut layer = Layer::raster(self.allocate_id(), name);
        layer.props.ink = Some(ink);
        layer.pixels = pixels;
        self.insert_top(layer)
    }

    fn sheets_from_spots(&mut self, store: Store) {
        let canvas = self.canvas();
        let spots: Vec<_> = self
            .channels
            .extract_if(.., |c| matches!(c.kind, ChannelKind::Spot { .. }))
            .collect();
        for c in spots {
            let ChannelKind::Spot { color, solidity } = c.kind else {
                continue;
            };
            let mut sheet = Pixels::new(store);
            let light = |v: &u8| {
                let v = 1.0 - f32::from(*v) / 255.0;
                [v, v, v, 1.0]
            };
            let block: Vec<_> = c.plane.read_rect(canvas).iter().map(light).collect();
            sheet.write_rect(canvas, &block);
            self.add_sheet(&c.name, SheetInk { color, solidity }, sheet);
        }
    }

    /// Puts the first channels together as the ones of `request`'s mode, as
    /// they are. The others become spot channels. False if the picture was
    /// only drawn as it looks, for modes that are not made of channels.
    pub(super) fn join_channels(&mut self, request: &ModeRequest) -> bool {
        let sheets: Vec<Layer> = self
            .root
            .iter()
            .filter_map(|id| self.layer(*id).cloned())
            .collect();
        let (mode, many) = match request {
            ModeRequest::Rgb => (ColorMode::Rgb, 3),
            ModeRequest::Lab => (ColorMode::Lab, 3),
            ModeRequest::Cmyk => (ColorMode::Cmyk, 4),
            _ => (ColorMode::Gray, 1),
        };
        let canvas = self.canvas();
        let looked = sheets.len() < many;
        let look = looked.then(|| crate::composite::render_look(self, canvas));
        for l in &sheets {
            self.remove(l.id);
        }
        self.info.mode = if looked { ColorMode::Rgb } else { mode };
        let store = self.store();
        let mut layer = Layer::raster(self.allocate_id(), "Background");
        layer.pixels = Pixels::new(store);
        if let Some(look) = look {
            layer.pixels.write_rect(canvas, &look);
        } else {
            for c in tiles_in(canvas) {
                let rect = c.rect().intersect(canvas);
                let block = together(&sheets[..many], rect);
                layer.pixels.write_inks(rect, &block);
            }
            for l in &sheets[many..] {
                self.spot_from_sheet(l, canvas);
            }
        }
        layer.props.background = true;
        self.active = Some(self.insert_top(layer));
        !looked && (many > 1 || matches!(request, ModeRequest::Gray))
    }

    fn spot_from_sheet(&mut self, sheet: &Layer, canvas: IRect) {
        let ink = sheet.props.ink.unwrap_or_default();
        let amount = |p: &[f32; 4]| ((1.0 - p[0]) * 255.0 + 0.5) as u8;
        let data: Vec<u8> = sheet.read_canvas(canvas).iter().map(amount).collect();
        let mut plane = crate::tile::Plane::new(0);
        plane.write_rect(canvas, &data);
        let kind = ChannelKind::Spot {
            color: ink.color,
            solidity: ink.solidity,
        };
        self.add_channel(Some(sheet.props.name.clone()), kind, plane);
    }
}

/// Sheets as the channels of one picture.
fn together(sheets: &[Layer], rect: IRect) -> Vec<InkPx> {
    let read: Vec<_> = sheets.iter().map(|l| l.read_canvas(rect)).collect();
    (0..rect.area())
        .map(|i| {
            let v = |n: usize| read.get(n).unwrap_or(&read[0])[i][0];
            [v(0), v(1), v(2), 1.0, v(3)]
        })
        .collect()
}
