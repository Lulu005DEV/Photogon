//! The one compositor, used by both the screen and every export.

mod advanced;
mod content;
mod dirty;
mod flat;
mod mix;
mod options;
mod overlay;
mod passing;
mod sheets;
mod small;
mod small_means;
mod stack;
mod style;

pub use dirty::{Part, dirty_parts_for, dirty_tiles};
pub use flat::flatten_px;
pub use small::{Small, can_be_small};

use rayon::prelude::*;

use crate::cms::{ViewAids, ViewTransform};
use crate::color::{Rgba8, from_f32};
use crate::depth::Px;
use crate::doc::{Document, LayerKind};
use crate::geom::IRect;
use crate::mode::ColorMode;
use crate::space::{Cmyk, Lab, Linear, Own, Rgb, Space};
use crate::tile::{InkPx, Pixels, Store, TILE, TileCoord, tiles_in};

/// How high the bands are that a large area is drawn in, side by side.
const BAND: i32 = 2 * TILE;

/// Composites a canvas rectangle to straight-alpha pixels in the picture's
/// own values. They are exactly what the layers hold, so 16-bit detail and HDR
/// values survive.
pub fn render_in<S: Space>(doc: &Document, own: &Own, rect: IRect) -> Vec<S::Px> {
    if rect.h <= BAND || rect.w < TILE {
        return render_band::<S>(doc, own, rect);
    }
    let mut out = vec![S::Px::default(); rect.area()];
    let bands = out.par_chunks_mut((BAND * rect.w) as usize).enumerate();
    bands.for_each(|(i, band)| {
        let h = band.len() as i32 / rect.w;
        let part = IRect::new(rect.x, rect.y + i as i32 * BAND, rect.w, h);
        band.copy_from_slice(&render_band::<S>(doc, own, part));
    });
    out
}

fn render_band<S: Space>(doc: &Document, own: &Own, rect: IRect) -> Vec<S::Px> {
    let wide = rect.inflate(reach(doc));
    let mut acc = vec![S::Px::default(); wide.area()];
    let rect_of = |rect| stack::Job { doc, own, rect };
    stack::composite::<S>(rect_of(wide), doc.root(), &mut acc);
    if wide == rect {
        return acc;
    }
    let left = (rect.x - wide.x) as usize;
    let rows = acc.chunks(wide.w.max(1) as usize);
    let rows = rows.skip((rect.y - wide.y) as usize).take(rect.h as usize);
    rows.flat_map(|r| r[left..left + rect.w as usize].iter().copied())
        .collect()
}

/// The picture's own values, four numbers per pixel. Of a CMYK picture they
/// are the sheet that is being worked on (`Document::on_sheets`).
pub fn render(doc: &Document, rect: IRect) -> Vec<Px> {
    let own = doc.own();
    match doc.info.mode {
        ColorMode::Cmyk => {
            let px = render_inks(doc, rect);
            px.into_iter().map(|p| own.sheet.view(p)).collect()
        }
        ColorMode::Multichannel => sheets::render(doc, rect),
        ColorMode::Lab => render_in::<Lab>(doc, &own, rect),
        _ if own.is_light() => render_in::<Linear>(doc, &own, rect),
        _ => render_in::<Rgb>(doc, &own, rect),
    }
}

/// All five numbers of a CMYK picture.
pub fn render_inks(doc: &Document, rect: IRect) -> Vec<InkPx> {
    // One sheet in view is about what tools read, not about how it is drawn.
    let own = doc.own();
    render_in::<Cmyk>(doc, &own, rect)
}

/// The picture's own values, all of them, whatever its mode: five numbers, of
/// which the last means something only in CMYK pictures.
pub fn render_whole(doc: &Document, rect: IRect) -> Vec<InkPx> {
    if doc.info.mode == ColorMode::Cmyk {
        return render_inks(doc, rect);
    }
    let px = render(doc, rect);
    px.iter().map(|p| [p[0], p[1], p[2], p[3], 1.0]).collect()
}

/// How wide the pieces are that `render_pixels` draws side by side: some tiles,
/// as a large shadow or blur is worked out anew for each piece.
const PIECE: i32 = 4 * TILE;

/// The picture's own values in `area`, stored as `store` says.
pub fn render_pixels(doc: &Document, area: IRect, store: Store) -> Pixels {
    let from = |v: i32| (v.div_euclid(PIECE)..).map(|i| i * PIECE);
    let tops = from(area.y).take_while(|y| *y < area.bottom());
    let pieces: Vec<IRect> = tops
        .flat_map(|y| {
            let lefts = from(area.x).take_while(|x| *x < area.right());
            lefts.map(move |x| IRect::new(x, y, PIECE, PIECE).intersect(area))
        })
        .collect();
    let drawn = pieces.into_par_iter().map(|rect| {
        let mut out = Pixels::new(store);
        out.write_inks(rect, &render_whole(doc, rect));
        out
    });
    drawn.reduce(|| Pixels::new(store), Pixels::beside)
}

/// How the picture looks: its own RGB values, or sRGB for pictures in other
/// modes. Tools that judge colors go by this.
pub fn render_look(doc: &Document, rect: IRect) -> Vec<Px> {
    let own = doc.own();
    match doc.info.mode {
        ColorMode::Cmyk => own.shown_inks(&render_inks(doc, rect)),
        ColorMode::Multichannel => sheets::render(doc, rect),
        _ => own.shown(render(doc, rect)),
    }
}

/// How far around a pixel the picture has a say in it: adjustment layers
/// such as Clarity look at what surrounds it, each at what is below it.
fn reach(doc: &Document) -> i32 {
    let shown = doc.layers().filter(|l| l.props.visible);
    let each = shown.map(|l| match &l.props.kind {
        LayerKind::Adjustment(a) => a.reach(),
        _ => 0,
    });
    each.sum()
}

/// `render_look`, then kept inside the document's colour mode. This is what the
/// screen shows and what every export writes.
pub fn render_out(doc: &Document, rect: IRect) -> Vec<Px> {
    let mut pixels = render_look(doc, rect);
    doc.info.mode.finish(&mut pixels);
    pixels
}

/// The same rectangle as 8-bit pixels for the screen and for 8-bit files.
pub fn render_display(doc: &Document, rect: IRect) -> Vec<Rgba8> {
    render_out(doc, rect).into_iter().map(from_f32).collect()
}

/// A rendered canvas tile, clipped to the canvas.
#[derive(Clone, Debug)]
pub struct RenderedTile {
    pub coord: TileCoord,
    pub rect: IRect,
    pub pixels: Vec<Rgba8>,
}

/// Renders the given tiles in parallel. Tiles outside the canvas are skipped.
pub fn render_tiles(doc: &Document, coords: &[TileCoord]) -> Vec<RenderedTile> {
    tiles(doc, coords, None, None)
}

/// The same for parts of tiles; `rect` of each is the part inside the canvas.
pub fn render_parts(
    doc: &Document,
    parts: &[Part],
    view: Option<&ViewTransform>,
    aids: &ViewAids,
) -> Vec<RenderedTile> {
    drawn(doc, parts, view, Some(aids))
}

fn tiles(
    doc: &Document,
    coords: &[TileCoord],
    view: Option<&ViewTransform>,
    overlays: Option<&ViewAids>,
) -> Vec<RenderedTile> {
    let parts: Vec<Part> = coords.iter().map(|c| (*c, c.rect())).collect();
    drawn(doc, &parts, view, overlays)
}

fn drawn(
    doc: &Document,
    parts: &[Part],
    view: Option<&ViewTransform>,
    overlays: Option<&ViewAids>,
) -> Vec<RenderedTile> {
    let canvas = doc.canvas();
    parts
        .par_iter()
        .filter_map(|&(coord, part)| {
            let rect = part.intersect(canvas);
            if rect.is_empty() {
                return None;
            }
            let one = view.and_then(|v| v.one_channel(doc.is_light(), || render_whole(doc, rect)));
            let inks = doc.info.mode == ColorMode::Cmyk && one.is_none();
            let one = one.or_else(|| {
                let view = view.filter(|_| inks)?;
                view.numbers(|| render_whole(doc, rect))
            });
            let mut pixels = one.unwrap_or_else(|| {
                let mut pixels = render_out(doc, rect);
                if let Some(view) = view {
                    view.apply(&mut pixels);
                }
                pixels
            });
            if let Some(aids) = overlays {
                overlay::draw_channels(doc, rect, &mut pixels);
                overlay::draw_aids(doc, rect, &mut pixels, aids);
            }
            let pixels = pixels.into_iter().map(from_f32).collect();
            Some(RenderedTile {
                coord,
                rect,
                pixels,
            })
        })
        .collect()
}

/// The whole canvas as one row-major image, rendered tile by tile.
pub fn flatten(doc: &Document) -> Vec<Rgba8> {
    let canvas = doc.canvas();
    let coords: Vec<TileCoord> = tiles_in(canvas).collect();
    let mut out = vec![[0u8; 4]; canvas.area()];
    for tile in render_tiles(doc, &coords) {
        let w = tile.rect.w as usize;
        for (row, line) in tile.pixels.chunks_exact(w).enumerate() {
            let start = (tile.rect.y as usize + row) * canvas.w as usize + tile.rect.x as usize;
            out[start..start + w].copy_from_slice(line);
        }
    }
    out
}
