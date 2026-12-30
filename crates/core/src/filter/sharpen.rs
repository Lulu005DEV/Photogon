//! Blurs on four-channel images, and the sharpening built on them.

use rayon::prelude::*;

use super::bare::colors;
use super::{Image, blur, blur4};

/// Runs a single-channel filter over each of the four channels.
fn per_channel(image: &Image, f: impl Fn(&mut [f32]) + Sync) -> Vec<[f32; 4]> {
    let planes: Vec<Vec<f32>> = (0..4usize)
        .into_par_iter()
        .map(|c| {
            let mut plane: Vec<f32> = image.data.iter().map(|p| p[c]).collect();
            f(&mut plane);
            plane
        })
        .collect();
    (0..image.data.len())
        .map(|i| std::array::from_fn(|c| planes[c][i]))
        .collect()
}

pub(super) fn gaussian(image: &Image, radius: f32) -> Vec<[f32; 4]> {
    let (width, height) = (image.width, image.height);
    if radius >= blur::MEANS_FROM && !image.data.is_empty() {
        return blur4::four_means4(&image.data, width, height, radius);
    }
    per_channel(image, |p| {
        blur::four_means(p, width, height, radius);
    })
}

pub(super) fn boxed(image: &Image, radius: usize) -> Vec<[f32; 4]> {
    let soft = per_channel(&colors(image), |p| {
        blur::box_blur(p, image.width, image.height, radius);
    });
    soft.into_iter()
        .map(|[r, g, b, a]| [r * a, g * a, b * a, a])
        .collect()
}

/// `f` gets each color number and the blurred one.
fn against_blur(image: &Image, radius: f32, f: impl Fn(f32, f32) -> f32) -> Vec<[f32; 4]> {
    let own = colors(image);
    let soft = gaussian(&own, radius);
    let changed = |(p, s): (&[f32; 4], [f32; 4])| {
        let one = |c: usize| image.kept(f(p[c], s[c]) * p[3], p[3]);
        [one(0), one(1), one(2), p[3]]
    };
    own.data.iter().zip(soft).map(changed).collect()
}

/// `threshold`, in steps of 255, is taken off what is added.
pub(super) fn unsharp(image: &Image, radius: f32, amount: f32, threshold: u8) -> Vec<[f32; 4]> {
    let threshold = f32::from(threshold) / 255.0;
    against_blur(image, radius, |own, near| {
        let more = (own - near) * amount;
        own + more.signum() * (more.abs() - threshold).max(0.0)
    })
}

/// Keeps only fine detail, on a middle grey.
pub(super) fn high_pass(image: &Image, radius: f32) -> Vec<[f32; 4]> {
    against_blur(image, radius, |own, near| 0.5 + own - near)
}
