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
        // Between two that are as near the search takes the one it finds
        // first. Looking from the other end as well gives the other, so that
        // a mirrored picture comes out the same.
        let last = seen.len() - 1;
        let back: Vec<bool> = seen.iter().rev().copied().collect();
        let back = nearest(&back, image.width, image.height);
        for i in (0..seen.len()).filter(|&i| !seen[i]) {
            let (one, two) = (data[near[i]], data[last - back[last - i]]);
            let color = [0, 1, 2].map(|c| (one[c] + two[c]) / 2.0);
            data[i] = [color[0], color[1], color[2], 0.0];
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
