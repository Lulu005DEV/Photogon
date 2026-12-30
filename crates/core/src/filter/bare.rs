//! The colors of a picture on their own. Photoshop's sharpening, relief and Box
//! Blur work on them without the transparency: where nothing is, the nearest
//! color goes on. (Gaussian and Motion Blur weigh colors by how much there is.)

use rayon::prelude::*;

use super::Image;
use super::distance::nearest;

/// The colors without the transparency, which stays beside them.
pub(super) fn colors(image: &Image) -> Image {
    let bare = |p: &[f32; 4]| match p[3] {
        a if a > 0.0 => [p[0] / a, p[1] / a, p[2] / a, a],
        _ => [0.0; 4],
    };
    let mut data: Vec<[f32; 4]> = image.data.par_iter().map(bare).collect();
    let seen: Vec<bool> = data.iter().map(|p| p[3] > 0.0).collect();
    let (all, any) = (seen.iter().all(|s| *s), seen.contains(&true));
    if any && !all {
        let near = nearest(&seen, image.width, image.height);
        for (i, from) in near.into_iter().enumerate().filter(|(i, _)| !seen[*i]) {
            let [r, g, b, _] = data[from];
            data[i] = [r, g, b, 0.0];
        }
    }
    Image {
        rect: image.rect,
        width: image.width,
        height: image.height,
        data,
        open: image.open,
    }
}
