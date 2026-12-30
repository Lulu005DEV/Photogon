//! What is worked out once for a set of settings, from a small copy of the
//! picture: where its smooth base lies, how much haze there is, what glows.

use std::sync::Arc;

use rayon::prelude::*;

use super::area::Fit;
use super::block::Block;
use super::color::Colors;
use super::detail;
use super::glow::Spread;
use super::knobs::{COUNT, DEHAZE, EXPOSURE, Knobs, TEMPERATURE, TINT};
use super::masks::{Mask, Place};
use super::repair::repaired;
use super::settings::{Develop, Repair};
use super::source::Source;
use super::space::{Mat3, TO_SRGB, decode, encode, times};
use super::warp::Warp;
use super::weigh::Weigher;
use super::white;
use crate::geom::IRect;

/// The longer side of the small copy.
const SMALL: f32 = 520.0;

pub struct Plan {
    pub(super) source: Arc<Source>,
    pub settings: Develop,
    pub(super) warp: Warp,
    /// White balance and exposure for the whole picture.
    pub(super) white: Mat3,
    pub(super) base: Option<Fit>,
    /// The haze, and the color of the air.
    pub(super) haze: Option<(Fit, [f32; 3])>,
    pub(super) masks: Vec<(Weigher, Knobs)>,
    pub(super) colors: Colors,
    pub(super) glow: Option<Spread>,
    /// The whole picture, small, as it is shown, for the scopes.
    pub small: Block,
}

/// Keeps the source with its repairs, so that other sliders do not do them
/// again.
#[derive(Clone, Default)]
pub struct Repaired(Option<(Vec<Repair>, Arc<Source>)>);

impl Repaired {
    fn of(&mut self, source: &Arc<Source>, repairs: &[Repair]) -> Arc<Source> {
        if repairs.is_empty() {
            self.0 = None;
            return source.clone();
        }
        if let Some((done, own)) = &self.0
            && done == repairs
        {
            return own.clone();
        }
        let own = Arc::new(repaired(source, repairs));
        self.0 = Some((repairs.to_vec(), own.clone()));
        own
    }
}

pub(super) fn white_of(source: &Source, d: &Develop) -> Mat3 {
    let k = &d.knobs.0;
    let mut m = super::space::ONE;
    if let (Some([kelvin, tint]), Some(shot)) = (d.kelvin, source.as_shot) {
        m = white::adapt(white::light(kelvin, tint), white::light(shot[0], shot[1]));
    } else if k[TEMPERATURE] != 0.0 || k[TINT] != 0.0 {
        m = white::adapt(white::relative(k[TEMPERATURE], k[TINT]), white::D65);
    }
    let gain = source.gain * 2f32.powf(k[EXPOSURE]);
    m.map(|r| r.map(|v| v * gain))
}

impl Plan {
    pub fn new(source: &Arc<Source>, d: &Develop, kept: &mut Repaired) -> Self {
        let source = kept.of(source, &d.repairs);
        let warp = Warp::new(d, source.size());
        let masks = d.masks.iter().filter(|m| m.works()).map(|m| {
            let mut knobs = Knobs::default();
            knobs.add(&m.knobs, m.amount / 100.0);
            (Weigher::new(m, source.size()), knobs)
        });
        let mut plan = Self {
            white: white_of(&source, d),
            settings: d.clone(),
            masks: masks.collect(),
            colors: Colors::new(d),
            source,
            warp,
            base: None,
            haze: None,
            glow: None,
            small: Block::default(),
        };
        let scale = (SMALL / plan.warp.to.0.max(plan.warp.to.1)).min(1.0);
        let rect = plan.area(scale);
        if plan.needs_base() {
            plan.prepare(rect, scale);
        }
        plan.small = plan.render(rect, scale);
        plan.glow = Spread::new(
            &d.glow,
            &plan.small.colors(),
            rect.w as usize,
            rect.h as usize,
        );
        if plan.glow.is_some() {
            plan.small = plan.render(rect, scale);
        }
        plan
    }

    /// The strongest that knob `i` gets anywhere.
    pub(super) fn uses(&self, i: usize) -> bool {
        self.settings.knobs.0[i] != 0.0 || self.masks.iter().any(|m| m.1.0[i] != 0.0)
    }

    fn needs_base(&self) -> bool {
        self.source.is_raw() || (0..COUNT).any(|i| self.uses(i))
    }

    fn prepare(&mut self, rect: IRect, scale: f32) {
        let (px, _) = self.sample(rect, scale);
        let (w, h) = (rect.w as usize, rect.h as usize);
        let y = detail::brightness(&px, w, h);
        let r = (w.max(h) / 26).max(2);
        self.base = Some(Fit::new(&y, &y, r, 0.004));
        if !self.uses(DEHAZE) {
            return;
        }
        let dark = super::area::Field::from(w, h, |i| {
            encode(px[i][0].min(px[i][1]).min(px[i][2]).max(0.0))
        });
        let dark = dark.least((w.max(h) / 60).max(1));
        // The air is as bright as the haziest places are.
        let mut order: Vec<usize> = (0..w * h).collect();
        order.sort_unstable_by(|a, b| dark.v[*b].total_cmp(&dark.v[*a]));
        let top = &order[..(w * h / 200).max(1)];
        let mean = |k: usize| top.iter().map(|i| px[*i][k]).sum::<f32>() / top.len() as f32;
        let own = [mean(0), mean(1), mean(2)];
        let gray = (own[0] + own[1] + own[2]) / 3.0;
        // Mostly gray, so that a colored light does not turn the picture.
        let air = own.map(|v| (0.6 * gray + 0.4 * v).max(decode(0.5)));
        self.haze = Some((Fit::new(&y, &dark, r, 0.002), air));
    }

    /// How much of `mask` is at each pixel of `rect`, 0 to 255, whether it does
    /// anything or not.
    pub fn veil(&self, mask: &Mask, rect: IRect, scale: f32) -> Vec<u8> {
        let own = Weigher::new(mask, self.source.size());
        let (level, by) = self.source.level(scale);
        let (w, h) = self.warp.from;
        let one = |i: usize| {
            let x = (rect.x + (i % rect.w as usize) as i32) as f32 + 0.5;
            let y = (rect.y + (i / rect.w as usize) as i32) as f32 + 0.5;
            let (u, v) = self.warp.source(x / scale, y / scale);
            let p = level.between(u * by - 0.5, v * by - 0.5);
            let shown = self.first([p[0], p[1], p[2]]);
            (own.at([u / w, v / h], shown).clamp(0.0, 1.0) * 255.0 + 0.5) as u8
        };
        (0..rect.area()).into_par_iter().map(one).collect()
    }

    /// The picture's own color, before any slider, as sRGB: what masks look
    /// at.
    pub(super) fn first(&self, light: [f32; 3]) -> [f32; 3] {
        let shown = times(&TO_SRGB, light.map(|v| v * self.source.gain));
        shown.map(|v| encode(v.clamp(0.0, 1.0)))
    }

    /// That color at a place of the source.
    pub fn first_at(&self, place: Place) -> [f32; 3] {
        let (w, h) = self.warp.from;
        let level = &self.source.levels[0];
        let p = level.between(place[0] * w - 0.5, place[1] * h - 0.5);
        self.first([p[0], p[1], p[2]])
    }

    /// Width and height of the source.
    pub fn source_size(&self) -> (f32, f32) {
        self.warp.from
    }

    /// The finished picture at `scale`.
    pub fn area(&self, scale: f32) -> IRect {
        let side = |v: f32| ((v * scale).round() as i32).max(1);
        IRect::new(0, 0, side(self.warp.to.0), side(self.warp.to.1))
    }

    /// Size of the finished picture in full pixels.
    pub fn size(&self) -> (u32, u32) {
        (self.warp.to.0 as u32, self.warp.to.1 as u32)
    }

    pub fn warp(&self) -> &Warp {
        &self.warp
    }

    /// The whole picture at full size, piece by piece.
    pub fn whole(&self) -> Block {
        const PIECE: i32 = 1024;
        let area = self.area(1.0);
        let mut out = Block::new(area.w as usize, area.h as usize);
        for y in (0..area.h).step_by(PIECE as usize) {
            for x in (0..area.w).step_by(PIECE as usize) {
                let rect = IRect::new(x, y, PIECE, PIECE).intersect(area);
                let part = self.render(rect, 1.0);
                out.put(rect.x as usize, rect.y as usize, &part);
            }
        }
        out
    }
}
