//! Red Eye: finds the red patch nearest a click and turns it into a dark,
//! neutral pupil. Only colour is used to find it, so it cannot tell a red eye
//! from any other red thing inside the click area.

use super::{can_paint, selection_weights};
use crate::depth::Px;
use crate::doc::{Document, LayerId};
use crate::geom::IRect;

/// How red a pixel is: 0 for grey or any colour that is not red-led, up to 1
/// for a pure, bright red.
fn redness(p: Px) -> f32 {
    if p[3] <= 0.0 {
        return 0.0;
    }
    let other = p[1].max(p[2]);
    if p[0] < 0.2 || p[0] <= other {
        return 0.0;
    }
    ((p[0] - other) / p[0]).clamp(0.0, 1.0)
}

/// Pixels that count as part of the red patch.
const RED: f32 = 0.45;

/// Where the red patch is: the connected run of red pixels that starts at the
/// reddest pixel near the middle of `rect`.
fn find(pixels: &[Px], w: usize, h: usize) -> Vec<bool> {
    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
    let reach = cx.min(cy).max(1.0);
    let score = |i: usize| {
        let (x, y) = ((i % w) as f32 - cx, (i / w) as f32 - cy);
        redness(pixels[i]) - 0.5 * x.hypot(y) / reach
    };
    let seed = (0..w * h)
        .filter(|&i| redness(pixels[i]) >= RED)
        .max_by(|&a, &b| score(a).total_cmp(&score(b)));
    let mut found = vec![false; w * h];
    let mut todo: Vec<usize> = seed.into_iter().collect();
    while let Some(i) = todo.pop() {
        if found[i] || redness(pixels[i]) < RED {
            continue;
        }
        found[i] = true;
        let (x, y) = (i % w, i / w);
        let next = [
            (x > 0).then(|| i - 1),
            (x + 1 < w).then(|| i + 1),
            (y > 0).then(|| i - w),
            (y + 1 < h).then(|| i + w),
        ];
        todo.extend(next.into_iter().flatten().filter(|&j| !found[j]));
    }
    found
}

/// How much of the correction each pixel gets: full inside the red patch and
/// fading over the two pixels around it, where the red edge is only partly red.
fn strength(found: &[bool], pixels: &[Px], w: usize, h: usize) -> Vec<f32> {
    let mut out = vec![0.0f32; w * h];
    for (i, &here) in found.iter().enumerate() {
        if !here {
            continue;
        }
        let (x, y) = ((i % w) as i32, (i / w) as i32);
        for dy in -2i32..=2 {
            for dx in -2i32..=2 {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                    continue;
                }
                let j = ny as usize * w + nx as usize;
                let near = if dx == 0 && dy == 0 {
                    1.0
                } else {
                    // Next to the patch only the reddish part is touched.
                    (redness(pixels[j]) / RED).min(1.0) * 0.8
                };
                out[j] = out[j].max(near);
            }
        }
    }
    out
}

/// Corrects the red patch inside the square of half-side `radius` around
/// `centre` on a layer. `darken` (0 to 1) also darkens the pupil. Returns
/// false if there is no red there or the layer cannot be painted.
pub fn red_eye(
    doc: &mut Document,
    id: LayerId,
    centre: (i32, i32),
    radius: i32,
    darken: f32,
) -> bool {
    if !doc.is_rgb() {
        return doc.in_rgb(id, None, |doc, _| red_eye(doc, id, centre, radius, darken));
    }
    let area = IRect::new(
        centre.0 - radius,
        centre.1 - radius,
        radius * 2 + 1,
        radius * 2 + 1,
    );
    let rect = area.intersect(doc.canvas());
    if rect.is_empty() || !can_paint(doc, id) {
        return false;
    }
    let weights = selection_weights(doc, rect);
    let Some(layer) = doc.layer_mut(id) else {
        return false;
    };
    let mut pixels = layer.read_canvas(rect);
    let (w, h) = (rect.w as usize, rect.h as usize);
    let found = find(&pixels, w, h);
    if !found.iter().any(|&f| f) {
        return false;
    }
    let amount = strength(&found, &pixels, w, h);
    let dark = 1.0 - 0.6 * darken.clamp(0.0, 1.0);
    for (i, px) in pixels.iter_mut().enumerate() {
        let s = amount[i] * f32::from(weights[i]) / 255.0;
        if s <= 0.0 {
            continue;
        }
        let grey = (px[1] + px[2]) / 2.0 * dark;
        let target = [grey, px[1] * dark, px[2] * dark];
        for k in 0..3 {
            px[k] += (target[k] - px[k]) * s;
        }
    }
    layer.write_painted(rect, &pixels);
    true
}
