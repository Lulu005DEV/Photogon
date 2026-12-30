//! What the histogram and the vectorscope show, from the small copy.

use super::block::Block;

/// How many pixels have each level of red, green and blue.
pub type Levels = [[u32; 256]; 3];

pub fn levels(b: &Block) -> Levels {
    let mut out = [[0; 256]; 3];
    for p in &b.px {
        for (k, bins) in out.iter_mut().enumerate() {
            bins[(p[k].clamp(0.0, 1.0) * 255.0 + 0.5) as usize] += 1;
        }
    }
    out
}

/// Whether more than a few pixels are at the very bottom, and at the top.
pub fn clipped(l: &Levels) -> ([bool; 3], [bool; 3]) {
    let all: u32 = l[0].iter().sum();
    let few = all / 4000;
    (
        std::array::from_fn(|k| l[k][0] > few),
        std::array::from_fn(|k| l[k][255] > few),
    )
}

/// Side of the vectorscope's picture.
pub const SIDE: usize = 192;

/// How many pixels have each color, without their brightness: gray in the
/// middle, and the hues round it as on a color wheel with red to the right.
pub fn vectors(b: &Block) -> Vec<u32> {
    let mut out = vec![0; SIDE * SIDE];
    for p in &b.px {
        let [x, y] = place([p[0], p[1], p[2]]);
        let at = |v: f32| ((v + 1.0) / 2.0 * SIDE as f32) as usize;
        out[at(-y).min(SIDE - 1) * SIDE + at(x).min(SIDE - 1)] += 1;
    }
    out
}

/// Where a color lies: -1 to 1 to the right and up.
pub fn place(c: [f32; 3]) -> [f32; 2] {
    let (r, g, b) = (c[0], c[1], c[2]);
    [
        (r - 0.5 * g - 0.5 * b).clamp(-1.0, 1.0),
        ((g - b) * 0.866).clamp(-1.0, 1.0),
    ]
}
