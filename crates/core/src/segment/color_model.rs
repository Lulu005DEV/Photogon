//! The colours of an area as a few soft clusters.

/// A mixture of axis-aligned Gaussians fitted by k-means.
pub(super) struct Model {
    parts: Vec<([f32; 3], [f32; 3], f32)>,
}

impl Model {
    pub(super) fn fit(points: &[[f32; 3]], k: usize) -> Self {
        let step = (points.len() / 20_000).max(1);
        let sample: Vec<[f32; 3]> = points.iter().step_by(step).copied().collect();
        let k = k.min(sample.len().max(1));
        let mut order: Vec<usize> = (0..sample.len()).collect();
        order.sort_by(|&a, &b| {
            sample[a]
                .iter()
                .sum::<f32>()
                .total_cmp(&sample[b].iter().sum::<f32>())
        });
        let mut centres: Vec<[f32; 3]> = (0..k)
            .map(|i| {
                sample
                    .get(
                        order
                            .get((2 * i + 1) * order.len() / (2 * k))
                            .copied()
                            .unwrap_or(0),
                    )
                    .copied()
                    .unwrap_or([0.5; 3])
            })
            .collect();
        let mut owner = vec![0usize; sample.len()];
        for _ in 0..6 {
            for (o, p) in owner.iter_mut().zip(&sample) {
                *o = nearest(&centres, *p);
            }
            for (c, centre) in centres.iter_mut().enumerate() {
                let own: Vec<_> = sample
                    .iter()
                    .zip(&owner)
                    .filter(|(_, o)| **o == c)
                    .collect();
                if !own.is_empty() {
                    *centre = [0, 1, 2]
                        .map(|i| own.iter().map(|(p, _)| p[i]).sum::<f32>() / own.len() as f32);
                }
            }
        }
        let parts = (0..k)
            .filter_map(|c| {
                let own: Vec<_> = sample
                    .iter()
                    .zip(&owner)
                    .filter(|(_, o)| **o == c)
                    .map(|(p, _)| p)
                    .collect();
                let n = own.len() as f32;
                (n > 0.0).then(|| {
                    let var = [0, 1, 2].map(|i| {
                        (own.iter()
                            .map(|p| (p[i] - centres[c][i]).powi(2))
                            .sum::<f32>()
                            / n)
                            .max(4e-4)
                    });
                    (centres[c], var, n / sample.len() as f32)
                })
            })
            .collect();
        Self { parts }
    }

    /// The colors the clusters lie round.
    pub(super) fn centers(&self) -> Vec<[f32; 3]> {
        self.parts.iter().map(|p| p.0).collect()
    }

    /// Negative log likelihood of colour `p`.
    pub(super) fn cost(&self, p: [f32; 3]) -> f64 {
        let total: f32 = self
            .parts
            .iter()
            .map(|(mean, var, weight)| {
                let d: f32 = (0..3).map(|i| (p[i] - mean[i]).powi(2) / var[i]).sum();
                let norm = (var[0] * var[1] * var[2]).sqrt() * 15.75;
                weight * (-0.5 * d).exp() / norm
            })
            .sum();
        -f64::from(total.max(1e-12)).ln()
    }
}

fn nearest(centres: &[[f32; 3]], p: [f32; 3]) -> usize {
    let d = |c: &[f32; 3]| (0..3).map(|i| (p[i] - c[i]).powi(2)).sum::<f32>();
    (0..centres.len())
        .min_by(|&a, &b| d(&centres[a]).total_cmp(&d(&centres[b])))
        .unwrap_or(0)
}
