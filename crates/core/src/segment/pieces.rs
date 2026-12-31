//! The connected pieces of a mask, and putting away the ones that are only
//! specks.

use crate::geom::beside;

/// Calls `see` with every connected piece: whether it is on, and its pixels.
fn each_piece(on: &[bool], (w, h): (usize, usize), mut see: impl FnMut(bool, &[usize])) {
    let mut seen = vec![false; on.len()];
    let mut piece = Vec::new();
    for start in 0..on.len() {
        if seen[start] {
            continue;
        }
        piece.clear();
        piece.push(start);
        seen[start] = true;
        let mut next = 0;
        while let Some(&i) = piece.get(next) {
            next += 1;
            for n in beside(i, w, h) {
                if !seen[n] && on[n] == on[start] {
                    seen[n] = true;
                    piece.push(n);
                }
            }
        }
        see(on[start], &piece);
    }
}

/// Turns over every piece that has no pixel of its own kind that was sure:
/// `depth` is 0 for those, and `was` says which kind they are. A kind without
/// any sure pixel is left alone.
pub(crate) fn only_joined(on: &mut [bool], was: &[bool], depth: &[u8], size: (usize, usize)) {
    let any = |kind: bool| was.iter().zip(depth).any(|(w, d)| *w == kind && *d == 0);
    let sure = [any(false), any(true)];
    let mut turn = Vec::new();
    each_piece(on, size, |kind, piece| {
        let held = piece.iter().any(|&i| depth[i] == 0 && was[i] == kind);
        if sure[usize::from(kind)] && !held {
            turn.extend_from_slice(piece);
        }
    });
    turn.iter().for_each(|&i| on[i] = !on[i]);
}

/// Turns over every piece, on or off, of fewer than `least` pixels.
pub(crate) fn without_specks(on: &mut [bool], size: (usize, usize), least: usize) {
    let mut turn = Vec::new();
    each_piece(on, size, |_, piece| {
        if piece.len() < least {
            turn.extend_from_slice(piece);
        }
    });
    turn.iter().for_each(|&i| on[i] = !on[i]);
}

/// Clears every piece of a mask (0 to 1) that is less than a tenth of the
/// largest one.
pub fn without_crumbs(mask: &mut [f32], size: (usize, usize)) {
    let on: Vec<bool> = mask.iter().map(|v| *v > 0.0).collect();
    let mut sizes = Vec::new();
    each_piece(&on, size, |kind, piece| {
        if kind {
            sizes.push((piece.len(), piece[0]));
        }
    });
    let most = sizes.iter().map(|s| s.0).max().unwrap_or(0);
    let crumbs: Vec<usize> = sizes
        .iter()
        .filter(|s| s.0 * 10 < most)
        .map(|s| s.1)
        .collect();
    if crumbs.is_empty() {
        return;
    }
    let mut start = crumbs.into_iter().peekable();
    each_piece(&on, size, |_, piece| {
        if start.next_if_eq(&piece[0]).is_some() {
            piece.iter().for_each(|&i| mask[i] = 0.0);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mask drawn with letters: `#` is on.
    fn drawn(rows: &[&str]) -> (Vec<bool>, (usize, usize)) {
        let on = rows.iter().flat_map(|r| r.bytes().map(|b| b == b'#'));
        (on.collect(), (rows[0].len(), rows.len()))
    }

    #[test]
    fn specks_and_pinholes_go() {
        let (mut on, size) = drawn(&["#....", ".###.", ".#.#.", ".###.", "....."]);
        without_specks(&mut on, size, 3);
        let (want, _) = drawn(&[".....", ".###.", ".###.", ".###.", "....."]);
        assert_eq!(on, want);
    }

    #[test]
    fn a_piece_that_nothing_sure_holds_goes() {
        let (mut on, size) = drawn(&["##..#", "##..#"]);
        let was = on.clone();
        // Sure are the first and the third column.
        let depth: Vec<u8> = (0..10)
            .map(|i| u8::from(i % 5 != 0 && i % 5 != 2))
            .collect();
        only_joined(&mut on, &was, &depth, size);
        let (want, _) = drawn(&["##...", "##..."]);
        assert_eq!(on, want);
    }

    #[test]
    fn crumbs_are_judged_by_the_largest_piece() {
        let (on, size) = drawn(&["######.#..", "######....", "######.###"]);
        let mut mask: Vec<f32> = on.iter().map(|v| f32::from(u8::from(*v))).collect();
        without_crumbs(&mut mask, size);
        assert_eq!((mask[7], mask[27], mask[0]), (0.0, 1.0, 1.0));
    }
}
