//! Small matrices and vectors.

pub type V3 = [f64; 3];
/// Rows.
pub type M3 = [V3; 3];

pub fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub fn scaled(a: V3, by: f64) -> V3 {
    a.map(|v| v * by)
}

pub fn sum(a: V3, b: V3) -> V3 {
    std::array::from_fn(|i| a[i] + b[i])
}

pub fn length(a: V3) -> f64 {
    dot(a, a).sqrt()
}

/// The matrix whose columns these are.
pub fn columns(a: V3, b: V3, c: V3) -> M3 {
    std::array::from_fn(|i| [a[i], b[i], c[i]])
}

pub fn inverse(m: &M3) -> Option<M3> {
    let c = [cross(m[1], m[2]), cross(m[2], m[0]), cross(m[0], m[1])];
    let d = dot(m[0], c[0]);
    (d.abs() > 1e-14).then(|| std::array::from_fn(|i| std::array::from_fn(|j| c[j][i] / d)))
}

/// A point of a plane sent through a matrix, with how far away it is.
pub fn send(m: &M3, x: f64, y: f64) -> (f64, f64, f64) {
    let v = [x, y, 1.0];
    let [a, b, z] = m.map(|r| dot(r, v));
    (a / z, b / z, z)
}
