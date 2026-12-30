//! Where a mesh takes single points.

use super::mesh::Mesh;

impl Mesh {
    /// Where the place `p` of the source lands. Outside the mesh it goes on
    /// the way the nearest part of the edge does.
    pub fn carry(&self, p: [f64; 2]) -> [f64; 2] {
        let mut best = (f64::MIN, p);
        for j in 0..self.rows - 1 {
            for i in 0..self.cols - 1 {
                let a = j * self.cols + i;
                let (b, c, d) = (a + 1, a + self.cols + 1, a + self.cols);
                for t in [[a, b, c], [a, c, d]] {
                    let Some(share) = shares(t.map(|k| self.src[k]), p) else {
                        continue;
                    };
                    // Inside a triangle no share is below zero.
                    let inside = share.iter().copied().fold(f64::MAX, f64::min);
                    if inside > best.0 {
                        let to = |k: usize| (0..3).map(|n| share[n] * self.dst[t[n]][k]).sum();
                        best = (inside, [to(0), to(1)]);
                    }
                    if inside >= -1e-9 {
                        return best.1;
                    }
                }
            }
        }
        best.1
    }
}

/// How much of each corner is in `p`; the three add up to one.
fn shares([a, b, c]: [[f64; 2]; 3], p: [f64; 2]) -> Option<[f64; 3]> {
    let det = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]);
    if det.abs() < 1e-12 {
        return None;
    }
    let s = ((b[1] - c[1]) * (p[0] - c[0]) + (c[0] - b[0]) * (p[1] - c[1])) / det;
    let t = ((c[1] - a[1]) * (p[0] - c[0]) + (a[0] - c[0]) * (p[1] - c[1])) / det;
    Some([s, t, 1.0 - s - t])
}

#[cfg(test)]
mod tests {
    use crate::geom::IRect;
    use crate::transform::quad_mesh;

    #[test]
    fn points_go_where_the_mesh_takes_them() {
        let to = [(10.0, 10.0), (110.0, 10.0), (110.0, 210.0), (10.0, 210.0)];
        let Some(mesh) = quad_mesh(IRect::new(0, 0, 100, 100), &to, 6) else {
            panic!("no mesh");
        };
        let near = |p: [f64; 2], q: [f64; 2]| (p[0] - q[0]).hypot(p[1] - q[1]) < 1e-6;
        assert!(near(mesh.carry([50.0, 25.0]), [60.0, 60.0]));
        assert!(near(mesh.carry([100.0, 100.0]), [110.0, 210.0]));
        assert!(
            near(mesh.carry([-10.0, 0.0]), [0.0, 10.0]),
            "beyond the edge"
        );
    }
}
