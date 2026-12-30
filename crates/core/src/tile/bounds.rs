//! Extents of stored content.

use std::collections::BTreeMap;

use super::{Plane, TILE, Texel, Tile};
use crate::geom::IRect;

impl<P: Texel> Plane<P> {
    /// Union of all allocated tile rectangles (coarse bounds).
    pub fn tile_bounds(&self) -> IRect {
        self.coords()
            .fold(IRect::EMPTY, |acc, c| acc.union(c.rect()))
    }

    /// Tight bounds of pixels for which `used` is true. Looks from the four
    /// sides inwards and stops where it meets something, so that a big
    /// picture costs no more than its rim.
    pub fn bounds_where(&self, used: impl Fn(&P) -> bool) -> IRect {
        const WIDE: usize = TILE as usize;
        let mut by_row: BTreeMap<i32, Vec<&Tile<P>>> = BTreeMap::new();
        let mut by_column: BTreeMap<i32, Vec<&Tile<P>>> = BTreeMap::new();
        for (coord, tile) in &self.tiles {
            by_row.entry(coord.y).or_default().push(tile);
            by_column.entry(coord.x).or_default().push(tile);
        }
        // The first line of the tiles, of those before `best`, with anything
        // in it. `at` gives the pixel at a place along a line.
        let first = |tiles: &[&Tile<P>], at: &dyn Fn(usize, usize) -> usize| -> Option<usize> {
            let mut best = WIDE;
            for tile in tiles {
                for along in 0..WIDE {
                    if let Some(n) = (0..best).find(|n| used(&tile[at(*n, along)])) {
                        best = n;
                    }
                    if best == 0 {
                        return Some(0);
                    }
                }
            }
            (best < WIDE).then_some(best)
        };
        let from_top = |n: usize, x: usize| n * WIDE + x;
        let from_bottom = |n: usize, x: usize| (WIDE - 1 - n) * WIDE + x;
        let from_left = |n: usize, y: usize| y * WIDE + n;
        let from_right = |n: usize, y: usize| y * WIDE + WIDE - 1 - n;
        let near = |all: &BTreeMap<i32, Vec<&Tile<P>>>, at: &dyn Fn(usize, usize) -> usize| {
            all.iter()
                .find_map(|(k, tiles)| Some(k * TILE + first(tiles, at)? as i32))
        };
        let far = |all: &BTreeMap<i32, Vec<&Tile<P>>>, at: &dyn Fn(usize, usize) -> usize| {
            all.iter()
                .rev()
                .find_map(|(k, tiles)| Some((k + 1) * TILE - first(tiles, at)? as i32))
        };
        let sides = (
            near(&by_column, &from_left),
            near(&by_row, &from_top),
            far(&by_column, &from_right),
            far(&by_row, &from_bottom),
        );
        match sides {
            (Some(x0), Some(y0), Some(x1), Some(y1)) => IRect::new(x0, y0, x1 - x0, y1 - y0),
            _ => IRect::EMPTY,
        }
    }

    /// `bounds_where`, remembered until the plane is next written. Only for
    /// one test of "used" per plane: the visible-pixel test.
    pub fn cached_alpha_bounds(&self, used: impl Fn(&P) -> bool) -> IRect {
        *self.alpha_cache.get_or_init(|| self.bounds_where(used))
    }

    /// Tight bounds of pixels that differ from the fill value.
    pub fn content_bounds(&self) -> IRect {
        let fill = self.fill;
        self.bounds_where(|p| *p != fill)
    }
}

impl Plane<[u8; 4]> {
    /// Tight bounds of pixels with non-zero alpha.
    pub fn alpha_bounds(&self) -> IRect {
        self.bounds_where(|p| p[3] != 0)
    }
}

#[cfg(test)]
mod tests {
    use crate::geom::IRect;
    use crate::tile::Plane;

    #[test]
    fn read_write_across_tiles() {
        let mut p: Plane<u8> = Plane::new(0);
        let rect = IRect::new(-3, 254, 6, 4);
        let data: Vec<u8> = (1..=24).collect();
        p.write_rect(rect, &data);
        assert_eq!(p.read_rect(rect), data);
        assert_eq!(p.tile_count(), 4);
        assert_eq!(p.content_bounds(), rect);
        assert_eq!(p.get(-3, 254), 1);
        assert_eq!(p.get(100, 100), 0);
    }

    #[test]
    fn bounds_are_the_same_as_looking_at_every_pixel() {
        let mut p: Plane<u8> = Plane::new(0);
        assert!(p.content_bounds().is_empty());
        let spots = [(300, 41), (-7, 600), (513, 90), (255, 256), (40, -300)];
        for (n, (x, y)) in spots.into_iter().enumerate() {
            p.set(x, y, 1);
            let some = &spots[..=n];
            let (x0, x1) = (
                some.iter().map(|s| s.0).min(),
                some.iter().map(|s| s.0).max(),
            );
            let (y0, y1) = (
                some.iter().map(|s| s.1).min(),
                some.iter().map(|s| s.1).max(),
            );
            let b = p.content_bounds();
            assert_eq!((Some(b.x), Some(b.right() - 1)), (x0, x1));
            assert_eq!((Some(b.y), Some(b.bottom() - 1)), (y0, y1));
        }
        // A tile that was written and cleared again counts for nothing.
        p.set(2000, 2000, 1);
        p.set(2000, 2000, 0);
        assert_eq!(p.content_bounds().right(), 514);
    }

    #[test]
    fn unchanged_writes_keep_tiles_shared() {
        let mut a: Plane<u8> = Plane::new(0);
        a.set(1, 1, 9);
        let mut b = a.clone();
        b.write_rect(IRect::new(1, 1, 1, 1), &[9]);
        assert!(a.same_as(&b));
        b.set(1, 1, 8);
        assert_eq!(a.changed_tiles(&b).len(), 1);
        assert_eq!(a.get(1, 1), 9);
    }
}
