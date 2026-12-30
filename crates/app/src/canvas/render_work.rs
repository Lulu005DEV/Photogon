//! What the background thread does for one request: tiles of the picture as
//! it is, or cut out of a small copy of it that is made much sooner.

use egui::{Color32, ColorImage};
use photogon_core::cms::{ViewSettings, ViewTransform};
use photogon_core::composite::{Part, Small, render_parts};
use photogon_core::{Document, IRect, TileCoord};

use super::renderer::Request;

/// What was drawn of a tile.
pub struct Drawn {
    pub coord: TileCoord,
    /// The part of the picture it is.
    pub rect: IRect,
    /// That is all there is of this tile.
    pub whole: bool,
    /// Its pixels, which may be fewer.
    pub image: ColorImage,
}

/// The pixels averaged over squares of `1 << level`. The view's own colours
/// are averaged, which is what a screen does with pixels too small to see.
fn reduced(pixels: &[[u8; 4]], (w, h): (usize, usize), level: u8) -> ColorImage {
    let step = 1usize << level;
    if step == 1 {
        return ColorImage::from_rgba_unmultiplied([w, h], pixels.as_flattened());
    }
    let (nw, nh) = (w.div_ceil(step), h.div_ceil(step));
    let mut out = Vec::with_capacity(nw * nh);
    for y in 0..nh {
        for x in 0..nw {
            let (mut sum, mut clear) = ([0u32; 3], 0u32);
            let mut count = 0;
            for row in (y * step..((y + 1) * step).min(h)).map(|v| v * w) {
                for p in &pixels[row + x * step..row + ((x + 1) * step).min(w)] {
                    let a = u32::from(p[3]);
                    (0..3).for_each(|i| sum[i] += u32::from(p[i]) * a);
                    clear += a;
                    count += 1;
                }
            }
            // Premultiplied, as textures are.
            let part = |v: u32| ((v + 127 * count) / (255 * count).max(1)).min(255) as u8;
            let a = (clear / count.max(1)) as u8;
            out.push(Color32::from_rgba_premultiplied(
                part(sum[0]),
                part(sum[1]),
                part(sum[2]),
                a,
            ));
        }
    }
    ColorImage::new([nw, nh], out)
}

pub struct Rendered {
    pub tab: u64,
    pub level: u8,
    pub quick: bool,
    pub tiles: Vec<Drawn>,
    /// Set when the colour view could not be prepared and the tiles show the
    /// stored numbers instead.
    pub warning: Option<String>,
}

/// The prepared view transform, kept while the profile and settings hold.
#[derive(Default)]
struct Prepared {
    key: Option<(Option<std::sync::Arc<Vec<u8>>>, ViewSettings)>,
    transform: Option<ViewTransform>,
    warning: Option<String>,
}

impl Prepared {
    fn for_request(&mut self, doc: &Document, view: &ViewSettings) -> &Self {
        let same = self.key.as_ref().is_some_and(|(icc, v)| {
            v == view
                && match (icc, &doc.info.icc) {
                    (Some(a), Some(b)) => std::sync::Arc::ptr_eq(a, b),
                    (None, None) => true,
                    _ => false,
                }
        });
        if !same {
            self.key = Some((doc.info.icc.clone(), view.clone()));
            match ViewTransform::build(&doc.profile(), view) {
                Ok(transform) => (self.transform, self.warning) = (transform, None),
                Err(e) => {
                    self.transform = None;
                    self.warning = Some(format!("Color view unavailable: {e}"));
                }
            }
        }
        self
    }
}

/// What the thread keeps from one request to the next.
#[derive(Default)]
pub(super) struct Worker {
    prepared: Prepared,
    /// Small layers of the pictures last drawn that way, by tab and level:
    /// one for what is in view and one for what is not.
    small: Vec<(u64, u8, Small)>,
}

/// How many of them are kept.
const SMALL: usize = 2;

impl Worker {
    /// Lets go of pictures that may be closed.
    pub fn forget(&mut self) {
        self.small.clear();
    }

    pub fn draw(&mut self, request: Request) -> Rendered {
        let Request { doc, tiles, .. } = &request;
        let view = self.prepared.for_request(doc, &request.view);
        let transform = view.transform.as_ref();
        let tiles = if request.quick {
            let (tab, level) = (request.tab, request.level);
            let known = self.small.iter().position(|s| (s.0, s.1) == (tab, level));
            let mut small = known.map_or_else(Small::default, |i| self.small.remove(i).2);
            let made = quick(&mut small, doc, tiles, transform, level);
            self.small.insert(0, (tab, level, small));
            self.small.truncate(SMALL);
            made
        } else {
            let aids = &request.view.aids;
            let made = render_parts(doc, tiles, transform, aids).into_iter();
            made.map(|t| {
                let size = (t.rect.w as usize, t.rect.h as usize);
                let image = reduced(&t.pixels, size, request.level);
                drawn(doc, t.coord, t.rect, image)
            })
            .collect()
        };
        Rendered {
            tab: request.tab,
            level: request.level,
            quick: request.quick,
            tiles,
            warning: view.warning.clone(),
        }
    }
}

fn drawn(doc: &Document, coord: TileCoord, rect: IRect, image: ColorImage) -> Drawn {
    Drawn {
        coord,
        rect,
        whole: rect == coord.rect().intersect(doc.canvas()),
        image,
    }
}

/// The parts cut out of the small picture.
fn quick(
    small: &mut Small,
    doc: &Document,
    parts: &[Part],
    view: Option<&ViewTransform>,
    level: u8,
) -> Vec<Drawn> {
    let canvas = doc.canvas();
    let rects: Vec<IRect> = parts.iter().map(|p| p.1.intersect(canvas)).collect();
    let made = small.render(doc, level, &rects, view);
    let step = 1 << level;
    let cut = |(coord, rect): (TileCoord, IRect)| {
        let (x, y) = (rect.x >> level, rect.y >> level);
        let (w, h) = ((rect.w + step - 1) >> level, (rect.h + step - 1) >> level);
        let area = IRect::new(x, y, w, h);
        let mut px = vec![[0u8; 4]; area.area()];
        for tile in &made {
            let both = tile.rect.intersect(area);
            for line in both.y..both.bottom() {
                let from = (line - tile.rect.y) * tile.rect.w + both.x - tile.rect.x;
                let to = (line - y) * w + both.x - x;
                let (from, to, n) = (from as usize, to as usize, both.w as usize);
                px[to..to + n].copy_from_slice(&tile.pixels[from..from + n]);
            }
        }
        let size = [w as usize, h as usize];
        let image = ColorImage::from_rgba_unmultiplied(size, px.as_flattened());
        drawn(doc, coord, rect, image)
    };
    let all = parts.iter().map(|p| p.0).zip(rects);
    all.filter(|(_, r)| !r.is_empty()).map(cut).collect()
}
