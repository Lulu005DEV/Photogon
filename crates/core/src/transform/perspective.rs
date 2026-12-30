//! Perspective Crop: four corners of something seen at an angle are
//! stretched into a straight rectangle.

/// Top left, top right, bottom right and bottom left corners, in canvas
/// pixels.
pub type Quad = [(f64, f64); 4];

/// Samples per pixel along each side: one when the picture is cut out at
/// its own size, more when it is shrunk, so that detail is averaged.
pub(super) fn samples(quad: &Quad, w: i32, h: i32) -> usize {
    let (w, h) = (f64::from(w), f64::from(h));
    let shrink = (distance(quad[0], quad[1]) / w)
        .max(distance(quad[3], quad[2]) / w)
        .max(distance(quad[0], quad[3]) / h)
        .max(distance(quad[1], quad[2]) / h);
    (shrink - 0.25).ceil().clamp(1.0, 3.0) as usize
}

fn distance(a: (f64, f64), b: (f64, f64)) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// The size of the straightened picture: the average length of each pair
/// of opposite sides.
pub fn straight_size(quad: &Quad) -> (i32, i32) {
    let w = (distance(quad[0], quad[1]) + distance(quad[3], quad[2])) / 2.0;
    let h = (distance(quad[0], quad[3]) + distance(quad[1], quad[2])) / 2.0;
    (w.round().max(1.0) as i32, h.round().max(1.0) as i32)
}

/// True if the corners go round in one direction and no three are in a line.
pub(crate) fn is_convex(quad: &Quad) -> bool {
    let turn = |i: usize| {
        let (a, b, c) = (quad[i], quad[(i + 1) % 4], quad[(i + 2) % 4]);
        (b.0 - a.0) * (c.1 - b.1) - (b.1 - a.1) * (c.0 - b.0)
    };
    let first = turn(0);
    first.abs() > 1e-6 && (1..4).all(|i| turn(i) * first > 1e-6)
}

/// The map from the `w` × `h` result to the picture, as a 3 × 3 matrix.
pub(super) fn homography(quad: &Quad, w: f64, h: f64) -> Option<[f64; 9]> {
    solve(&[(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)], quad)
}

/// The 3 × 3 matrix that sends each corner of `from` to the matching corner
/// of `to`.
pub(crate) fn solve(from: &Quad, to: &Quad) -> Option<[f64; 9]> {
    // Eight equations for the eight unknowns (the last entry is 1).
    let mut m = [[0.0f64; 9]; 8];
    for i in 0..4 {
        let ((x, y), (u, v)) = (from[i], to[i]);
        m[2 * i] = [x, y, 1.0, 0.0, 0.0, 0.0, -u * x, -u * y, u];
        m[2 * i + 1] = [0.0, 0.0, 0.0, x, y, 1.0, -v * x, -v * y, v];
    }
    for col in 0..8 {
        let pivot = (col..8).max_by(|&a, &b| m[a][col].abs().total_cmp(&m[b][col].abs()))?;
        if m[pivot][col].abs() < 1e-12 {
            return None;
        }
        m.swap(col, pivot);
        let lead = m[col][col];
        m[col].iter_mut().for_each(|v| *v /= lead);
        for row in (0..8).filter(|&r| r != col) {
            let factor = m[row][col];
            let source = m[col];
            m[row]
                .iter_mut()
                .zip(source)
                .for_each(|(v, s)| *v -= factor * s);
        }
    }
    let mut out = [0.0; 9];
    for (i, row) in m.iter().enumerate() {
        out[i] = row[8];
    }
    out[8] = 1.0;
    Some(out)
}
