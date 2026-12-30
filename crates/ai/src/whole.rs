//! From a part of a thing to all of it. Asked about a point, the model often
//! means a part: a jacket, a car's window. Asked about a box round something it is
//! far better, so boxes of several shapes round the part are tried, and the
//! answer it is surest of becomes the next part, until nothing larger is surer.

use crate::click::{Click, Found, Hint, Seen};
use crate::{Map, Result};

/// How much wider and higher than the part the boxes are. The second row is
/// for a small part of something large, and tried when the first finds
/// nothing.
const BOXES: [&[(f32, f32)]; 2] = [
    &[
        (1.3, 1.3),
        (1.3, 2.2),
        (2.2, 1.3),
        (2.2, 2.2),
        (1.3, 3.6),
        (2.2, 3.6),
        (3.6, 2.2),
    ],
    &[
        (4.0, 4.0),
        (2.0, 7.0),
        (6.0, 3.0),
        (3.0, 11.0),
        (7.0, 7.0),
        (11.0, 6.0),
    ],
];
/// So sure the model has to be of something larger.
const SURE: f32 = 0.88;
/// So much larger it has to be.
const LARGER: f32 = 1.15;
/// Nothing is a thing that fills more of the picture than this.
const MOST: f32 = 0.5;
const ROUNDS: usize = 4;

/// The share of the map that is the object.
fn size(m: &Map) -> f32 {
    let on = m.data.iter().filter(|v| **v > 0.5).count();
    on as f32 / m.data.len().max(1) as f32
}

/// How little the outline depends on where exactly it is drawn.
fn firm(m: &Map) -> f32 {
    let over = |t: f32| m.data.iter().filter(|v| **v > t).count() as f32;
    over(0.65) / over(0.35).max(1.0)
}

fn covers(m: &Map, (u, v): (f32, f32)) -> bool {
    let (x, y) = ((u * m.w as f32) as usize, (v * m.h as f32) as usize);
    let inside = x < m.w && y < m.h;
    inside && m.data[y * m.w + x] > 0.5
}

/// Whether it runs along three sides of the picture or more, as a wall, a
/// table or the ground behind a thing does.
fn is_ground(m: &Map) -> bool {
    let on = |x: usize, y: usize| usize::from(m.data[y * m.w + x] > 0.5);
    let across = |y: usize| (0..m.w).map(|x| on(x, y)).sum::<usize>() * 20 > m.w;
    let down = |x: usize| (0..m.h).map(|y| on(x, y)).sum::<usize>() * 20 > m.h;
    let sides = [across(0), across(m.h - 1), down(0), down(m.w - 1)];
    sides.iter().filter(|s| **s).count() >= 3
}

/// How much of `part` is in `whole`.
fn holds(whole: &Map, part: &Map) -> f32 {
    let (mut both, mut all) = (0.0f32, 0.0f32);
    for (w, _) in whole.data.iter().zip(&part.data).filter(|(_, p)| **p > 0.5) {
        both += f32::from(u8::from(*w > 0.5));
        all += 1.0;
    }
    both / all.max(1.0)
}

/// The box round the object, `by` times as wide and high, in pixels.
fn around(m: &Map, by: (f32, f32), (w, h): (f32, f32)) -> Option<[f32; 4]> {
    let a = m.area()?;
    let (sx, sy) = (w / m.w as f32, h / m.h as f32);
    let (cx, cy) = (a.x as f32 + a.w as f32 / 2.0, a.y as f32 + a.h as f32 / 2.0);
    let (hw, hh) = (a.w as f32 * by.0 / 2.0, a.h as f32 * by.1 / 2.0);
    Some([
        ((cx - hw) * sx).max(0.0),
        ((cy - hh) * sy).max(0.0),
        ((cx + hw) * sx).min(w),
        ((cy + hh) * sy).min(h),
    ])
}

impl Click {
    /// The thing at a point. `say` hears of the part first and then of each
    /// larger thing it belongs to, and says whether to go on.
    pub fn whole(
        &self,
        seen: &Seen,
        at: (f32, f32),
        mut say: impl FnMut(&Map) -> bool,
    ) -> Result<()> {
        let all = self.all(seen, &[Hint::On(at.0, at.1)])?;
        // Of answers that are about as sure the larger one is more of it.
        let sure = all.iter().map(|f| f.sure).fold(0.0, f32::max);
        let near = all.into_iter().filter(|f| f.sure >= sure - 0.05);
        let Some(mut now) = near.max_by(|a, b| size(&a.map).total_cmp(&size(&b.map))) else {
            return Ok(());
        };
        // Alone, what it says about a point counts for little.
        now.sure = SURE;
        if !say(&now.map) {
            return Ok(());
        }
        for _ in 0..ROUNDS {
            let mut best: Option<Found> = None;
            for by in BOXES[0] {
                best = self.surer(seen, at, (&now, best), *by)?;
                if !say(best.as_ref().map_or(&now.map, |b| &b.map)) {
                    return Ok(());
                }
            }
            for by in BOXES[1] {
                if best.is_some() {
                    break;
                }
                best = self.surer(seen, at, (&now, None), *by)?;
                if !say(best.as_ref().map_or(&now.map, |b| &b.map)) {
                    return Ok(());
                }
            }
            match best {
                Some(b) => now = b,
                None => break,
            }
        }
        Ok(())
    }

    /// Asks about a box round `now`. Something that holds it and is surer
    /// than `best` takes that one's place.
    fn surer(
        &self,
        seen: &Seen,
        at: (f32, f32),
        (now, mut best): (&Found, Option<Found>),
        by: (f32, f32),
    ) -> Result<Option<Found>> {
        let sides = seen.size();
        let place = (at.0 / sides.0, at.1 / sides.1);
        let Some(r) = around(&now.map, by, sides) else {
            return Ok(best);
        };
        let sizes = size(&now.map) * LARGER..MOST;
        for f in self.all(seen, &[Hint::Box(r), Hint::On(at.0, at.1)])? {
            let surer = f.sure >= best.as_ref().map_or(now.sure, |b| b.sure);
            let fits = sizes.contains(&size(&f.map)) && firm(&f.map) > 0.85 && !is_ground(&f.map);
            if surer && fits && covers(&f.map, place) && holds(&f.map, &now.map) > 0.85 {
                best = Some(f);
            }
        }
        Ok(best)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block() -> Map {
        // 10 to 19 across and 20 to 39 down on 100 by 100.
        let on = |i: usize| (10..20).contains(&(i % 100)) && (20..40).contains(&(i / 100));
        Map {
            w: 100,
            h: 100,
            data: (0..10_000).map(|i| f32::from(u8::from(on(i)))).collect(),
        }
    }

    #[test]
    fn a_box_grows_about_the_middle_and_stays_on_the_picture() {
        let m = block();
        assert_eq!(size(&m), 0.02);
        assert_eq!(
            around(&m, (1.0, 1.0), (200.0, 100.0)),
            Some([20.0, 20.0, 40.0, 40.0])
        );
        assert_eq!(
            around(&m, (4.0, 2.0), (200.0, 100.0)),
            Some([0.0, 10.0, 70.0, 50.0])
        );
        assert!(covers(&m, (0.15, 0.3)) && !covers(&m, (0.3, 0.15)));
        assert_eq!((firm(&m), holds(&m, &m)), (1.0, 1.0));
        assert!(!is_ground(&m));
        let ground = Map {
            data: m.data.iter().map(|v| 1.0 - v).collect(),
            ..m
        };
        assert!(is_ground(&ground));
    }
}
