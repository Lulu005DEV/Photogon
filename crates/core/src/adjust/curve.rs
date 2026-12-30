//! The curve through a set of control points: a natural cubic spline, which
//! is what Photoshop's Curves draw. Between far-apart points it can swing
//! past them; whoever uses it holds the result to 0..255.

/// The curve through the points (sorted by input) as a function. Input and
/// output are on the 0..255 scale; the output is not rounded or limited.
pub fn spline_fn(points: &[(u8, u8)]) -> impl Fn(f32) -> f32 + Send + Sync + use<> {
    let points: Vec<(f32, f32)> = points
        .iter()
        .map(|&(x, y)| (f32::from(x), f32::from(y)))
        .collect();
    natural(points)
}

/// The natural cubic spline through `p`; flat beyond its first and last
/// points.
pub(crate) fn natural(mut p: Vec<(f32, f32)>) -> impl Fn(f32) -> f32 + Send + Sync + use<> {
    p.sort_by(|a, b| a.0.total_cmp(&b.0));
    p.dedup_by(|a, b| a.0 == b.0);
    let n = p.len();
    let bend = bends(&p);
    move |x| {
        if n < 2 {
            return p.first().map_or(x, |&(_, y)| y);
        }
        if x <= p[0].0 {
            return p[0].1;
        }
        if x >= p[n - 1].0 {
            return p[n - 1].1;
        }
        let i = p.iter().rposition(|q| q.0 <= x).unwrap_or(0).min(n - 2);
        let h = p[i + 1].0 - p[i].0;
        let (a, b) = ((p[i + 1].0 - x) / h, (x - p[i].0) / h);
        let sag = (a * a * a - a) * bend[i] + (b * b * b - b) * bend[i + 1];
        a * p[i].1 + b * p[i + 1].1 + sag * h * h / 6.0
    }
}

/// How sharply the spline bends at every point (its second derivative):
/// none at the two ends, and everywhere else such that the pieces meet
/// without a kink. The equations form a band three wide, solved in one pass
/// down and one back up.
fn bends(p: &[(f32, f32)]) -> Vec<f32> {
    let n = p.len();
    let mut bend = vec![0.0f32; n];
    let mut above = vec![0.0f32; n];
    for i in 1..n.saturating_sub(1) {
        let (left, right) = (p[i].0 - p[i - 1].0, p[i + 1].0 - p[i].0);
        let kink = (p[i + 1].1 - p[i].1) / right - (p[i].1 - p[i - 1].1) / left;
        let middle = 2.0 * (left + right) - left * above[i - 1];
        above[i] = right / middle;
        bend[i] = (6.0 * kink - left * bend[i - 1]) / middle;
    }
    for i in (1..n.saturating_sub(1)).rev() {
        bend[i] -= above[i] * bend[i + 1];
    }
    bend
}

/// The 256-entry table for the given points (sorted by input).
pub fn spline(points: &[(u8, u8)]) -> [u8; 256] {
    let f = spline_fn(points);
    std::array::from_fn(|x| f(x as f32).round().clamp(0.0, 255.0) as u8)
}

#[cfg(test)]
mod tests {
    use super::{spline, spline_fn};

    #[test]
    fn passes_through_its_points_and_stays_in_range() {
        let table = spline(&[(0, 0), (64, 200), (255, 255)]);
        assert_eq!((table[0], table[64], table[255]), (0, 200, 255));
        // A natural spline swings above both neighbours here and is held.
        assert_eq!(table[140], 255);
        let identity = spline(&[(0, 0), (255, 255)]);
        assert_eq!(identity[100], 100);
        let line = spline(&[(0, 0), (60, 60), (180, 180), (255, 255)]);
        assert!((0..256).all(|i| usize::from(line[i]) == i));
    }

    #[test]
    fn three_points_give_the_textbook_spline() {
        // Through (0,0) (1,1) (2,0), scaled by 100: the bend in the middle is
        // -3, so halfway to it the height is 0.6875.
        let f = spline_fn(&[(0, 0), (100, 100), (200, 0)]);
        assert!((f(50.0) - 68.75).abs() < 0.01, "{}", f(50.0));
        assert!((f(150.0) - 68.75).abs() < 0.01, "{}", f(150.0));
    }

    #[test]
    fn the_function_is_smooth_between_whole_steps() {
        let f = spline_fn(&[(0, 0), (64, 120), (255, 255)]);
        let (a, b) = (f(100.0), f(100.5));
        assert!(b > a && (b - a) < 1.0, "{a} {b}");
        let flat = spline_fn(&[(10, 77)]);
        assert_eq!(flat(200.0), 77.0);
    }
}
