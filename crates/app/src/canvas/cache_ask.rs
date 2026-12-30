//! Which tiles are asked for next. A large picture that is shown smaller is
//! first drawn from a small copy, so that a slider or a new picture shows at
//! once, and properly as soon as nothing changes any more.

use std::time::{Duration, Instant};

use photogon_core::cms::ViewSettings;
use photogon_core::composite::{Part, can_be_small, dirty_parts_for};
use photogon_core::{Document, IRect, TILE, TileCoord};

use super::cache::{Cache, ELSEWHERE, Look};
use super::renderer::Renderer;

/// Tiles asked for at once: enough to keep the threads busy, and few enough
/// for the first ones to show soon.
const BATCH: usize = 96;
/// The same for drawing properly what is seen already, so that the next
/// change doesn't wait for long.
const REFINED: usize = 24;
/// So few tiles are drawn properly at once.
const FEW: usize = 16;
/// How long nothing must have changed before that begins.
const PAUSE: Duration = Duration::from_millis(200);

fn every_tile(canvas: IRect) -> impl Iterator<Item = TileCoord> {
    let (cols, rows) = ((canvas.w + TILE - 1) / TILE, (canvas.h + TILE - 1) / TILE);
    (0..rows).flat_map(move |y| (0..cols).map(move |x| TileCoord { x, y }))
}

fn same_profile(a: &Option<std::sync::Arc<Vec<u8>>>, b: &Option<std::sync::Arc<Vec<u8>>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => std::sync::Arc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}

/// What still has to be drawn, by how soon.
#[derive(Default)]
struct Wanted {
    in_view: Vec<TileCoord>,
    /// Seen already, but from a small copy.
    rough: Vec<TileCoord>,
    elsewhere: Vec<TileCoord>,
}

impl Cache {
    /// Asks the renderer for tiles that are missing, too coarse or out of
    /// date: those in view first, and then the rest much reduced, so that
    /// there is something to show when the view moves.
    pub fn sync(
        &mut self,
        tab: u64,
        doc: &Document,
        view: &ViewSettings,
        look: Look,
        renderer: &mut Renderer,
    ) {
        if self.in_flight {
            return;
        }
        self.note_changes(doc, view);
        let near = look.seen.inflate(TILE / 4);
        let wanted = self.wanted(doc, near, look.level);
        let far = look.level.max(ELSEWHERE);
        let small = |level: u8| level > 0 && can_be_small(doc, &view.aids);
        let waits = self.changed.map(|t| PAUSE.saturating_sub(t.elapsed()));
        let waits = waits.filter(|w| !w.is_zero());
        let mut in_view = false;
        let (mut tiles, level, quick) = if !wanted.in_view.is_empty() {
            let quick = wanted.in_view.len() > FEW && small(look.level);
            in_view = true;
            (wanted.in_view, look.level, quick)
        } else if wanted.rough.is_empty() && wanted.elsewhere.is_empty() {
            self.trim(near);
            return;
        } else if let Some(wait) = waits {
            renderer.later(wait);
            return;
        } else if !wanted.rough.is_empty() {
            let mut rough = wanted.rough;
            rough.truncate(REFINED);
            (rough, look.level, false)
        } else {
            (wanted.elsewhere, far, small(far))
        };
        self.in_view = in_view;
        if !quick {
            tiles.truncate(BATCH);
        }
        let parts = tiles
            .into_iter()
            .map(|c| self.part(c, level, quick))
            .collect();
        self.in_flight = renderer.submit(tab, doc.clone(), parts, view.clone(), level, quick);
    }

    /// Finds out what is different from what was drawn last.
    fn note_changes(&mut self, doc: &Document, view: &ViewSettings) {
        // A new profile or proof setting changes every tile.
        let unchanged = self
            .drawn_with
            .as_ref()
            .is_some_and(|(v, icc)| v == view && same_profile(icc, &doc.info.icc));
        if !unchanged {
            self.submitted = None;
        }
        let changed = dirty_parts_for(self.submitted.as_ref(), doc, &view.aids);
        if changed.is_empty() {
            return;
        }
        for (coord, part) in changed {
            let known = self.stale.entry(coord).or_insert(IRect::EMPTY);
            *known = known.union(part);
        }
        if self.submitted.is_some() {
            self.changed = Some(Instant::now());
        }
        self.drawn_with = Some((view.clone(), doc.info.icc.clone()));
        self.submitted = Some(doc.clone());
        let canvas = doc.canvas();
        let on = |c: &TileCoord| !c.rect().intersect(canvas).is_empty();
        self.tiles.retain(|c, _| on(c));
        self.stale.retain(|c, _| on(c));
        self.rough.retain(|c, _| on(c));
    }

    fn wanted(&self, doc: &Document, near: IRect, level: u8) -> Wanted {
        let mut wanted = Wanted::default();
        for c in every_tile(doc.canvas()) {
            let shown = !c.rect().intersect(near).is_empty();
            let enough = if shown { level } else { level.max(ELSEWHERE) };
            let good = self.tiles.get(&c).is_some_and(|t| t.level <= enough);
            match (good && !self.stale.contains_key(&c), shown) {
                (true, true) if self.rough.contains_key(&c) => wanted.rough.push(c),
                (true, _) => {}
                (false, true) => wanted.in_view.push(c),
                (false, false) => wanted.elsewhere.push(c),
            }
        }
        wanted
    }

    /// What to draw of a tile: only what has changed, where the rest is there
    /// already at that size.
    fn part(&mut self, c: TileCoord, level: u8, quick: bool) -> Part {
        let whole = c.rect();
        let mut changed = self.stale.remove(&c);
        // What was only shown quickly is put right along with it.
        if let Some(rough) = (!quick).then(|| self.rough.remove(&c)).flatten() {
            changed = Some(changed.unwrap_or(IRect::EMPTY).union(rough));
        }
        let there = self.tiles.get(&c).is_some_and(|t| t.level == level);
        let Some(changed) = changed.filter(|_| there) else {
            return (c, whole);
        };
        // In steps of the pixels it is shown with.
        let step = 1 << level;
        let down = |v: i32| v.div_euclid(step) * step;
        let up = |v: i32| -(-v).div_euclid(step) * step;
        let (x, y) = (down(changed.x), down(changed.y));
        let part = IRect::new(x, y, up(changed.right()) - x, up(changed.bottom()) - y);
        (c, part.intersect(whole))
    }
}
