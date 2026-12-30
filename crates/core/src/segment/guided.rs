//! Guided filter (He, Sun and Tang): smooths a mask while keeping it glued to
//! the edges of a guide image.

use super::image::Image;
use crate::filter::blur::box_blur;

fn mean(data: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let mut out = data.to_vec();
    box_blur(&mut out, w, h, r);
    out
}

/// `mask` (0..=1 per pixel) filtered with `image` as the guide. `radius` is the
/// window size; `eps` the edge sensitivity (smaller keeps more edge detail).
pub fn guided_filter(image: &Image, mask: &[f32], radius: usize, eps: f32) -> Vec<f32> {
    let (w, h) = (image.w, image.h);
    let guide = image.luma();
    let mean_i = mean(&guide, w, h, radius);
    let mean_p = mean(mask, w, h, radius);
    let ii: Vec<f32> = guide.iter().map(|g| g * g).collect();
    let ip: Vec<f32> = guide.iter().zip(mask).map(|(g, p)| g * p).collect();
    let (corr_i, corr_ip) = (mean(&ii, w, h, radius), mean(&ip, w, h, radius));
    let mut a = vec![0.0; w * h];
    let mut b = vec![0.0; w * h];
    for i in 0..w * h {
        let var = corr_i[i] - mean_i[i] * mean_i[i];
        let cov = corr_ip[i] - mean_i[i] * mean_p[i];
        a[i] = cov / (var + eps);
        b[i] = mean_p[i] - a[i] * mean_i[i];
    }
    let (mean_a, mean_b) = (mean(&a, w, h, radius), mean(&b, w, h, radius));
    (0..w * h)
        .map(|i| (mean_a[i] * guide[i] + mean_b[i]).clamp(0.0, 1.0))
        .collect()
}
