//! What a box or a loose line around an object says about it.

use photogon_core::IRect;
use photogon_core::select;

/// The box around a line, cut to the canvas.
pub(super) fn bounds(line: &[(f32, f32)], canvas: IRect) -> IRect {
    let low = line
        .iter()
        .fold((f32::MAX, f32::MAX), |a, p| (a.0.min(p.0), a.1.min(p.1)));
    let high = line
        .iter()
        .fold((f32::MIN, f32::MIN), |a, p| (a.0.max(p.0), a.1.max(p.1)));
    if line.is_empty() {
        return IRect::EMPTY;
    }
    let (x, y) = (low.0.floor() as i32, low.1.floor() as i32);
    IRect::from_corners(x, y, high.0.ceil() as i32, high.1.ceil() as i32).intersect(canvas)
}

/// Leaves out what lies outside of the line. The line is loose, so a little
/// around it still counts.
pub(super) fn inside(mask: &mut [f32], line: &[(f32, f32)], canvas: IRect) {
    if line.len() < 3 {
        return;
    }
    let count = line.len() as f32;
    let sum = line.iter().fold((0.0, 0.0), |a, p| (a.0 + p.0, a.1 + p.1));
    let middle = (sum.0 / count, sum.1 / count);
    let wider = |p: &(f32, f32)| {
        let far = |c: f32, m: f32| m + (c - m) * 1.08;
        (far(p.0, middle.0), far(p.1, middle.1))
    };
    let line: Vec<_> = line.iter().map(wider).collect();
    let cover = select::polygon(&line, canvas, true);
    let mut kept = vec![0.0; mask.len()];
    let (w, row) = (canvas.w.max(0) as usize, cover.rect.w.max(1) as usize);
    for (y, from) in cover.data.chunks(row).enumerate() {
        let start = (cover.rect.y as usize + y) * w + cover.rect.x as usize;
        for (x, c) in from.iter().enumerate() {
            kept[start + x] = mask[start + x] * f32::from(*c) / 255.0;
        }
    }
    mask.copy_from_slice(&kept);
}

/// Whether an answer leaves so much of the box empty that the object is most
/// likely not all there. A box is drawn round all of it.
pub(super) fn is_little(mask: &[f32], w: usize, [l, t, r, b]: [f32; 4]) -> bool {
    let on = mask.iter().enumerate().filter(|(_, v)| **v > 0.5);
    let end = [f32::MAX, f32::MAX, 0.0, 0.0];
    let found = on.fold(end, |e, (i, _)| {
        let (x, y) = ((i % w) as f32, (i / w) as f32);
        [e[0].min(x), e[1].min(y), e[2].max(x), e[3].max(y)]
    });
    let size = (found[2] - found[0]).max(0.0) * (found[3] - found[1]).max(0.0);
    size < (r - l) * (b - t) * 0.6
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_that_leaves_the_box_empty_is_little() {
        let mask = |wide: usize| -> Vec<f32> {
            let on =
                |i: usize| (10..10 + wide).contains(&(i % 100)) && (10..50).contains(&(i / 100));
            (0..6000).map(|i| f32::from(u8::from(on(i)))).collect()
        };
        let area = [8.0, 8.0, 92.0, 52.0];
        assert!(!is_little(&mask(78), 100, area) && is_little(&mask(30), 100, area));
        assert!(is_little(&[0.0; 6000], 100, area));
    }

    #[test]
    fn a_line_leaves_out_what_is_outside_of_it() {
        let canvas = IRect::new(0, 0, 100, 60);
        let mut mask = vec![1.0; 6000];
        let line = [(20.0, 10.0), (60.0, 10.0), (60.0, 50.0), (20.0, 50.0)];
        inside(&mut mask, &line, canvas);
        let at = |x: usize, y: usize| mask[y * 100 + x];
        assert_eq!(
            (at(40, 30), at(60, 30), at(70, 30), at(5, 30)),
            (1.0, 1.0, 0.0, 0.0)
        );
        assert_eq!(bounds(&line, canvas), IRect::new(20, 10, 40, 40));
        assert!(bounds(&[], canvas).is_empty());
    }
}
