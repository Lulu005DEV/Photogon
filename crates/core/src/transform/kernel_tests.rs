use super::*;

fn step() -> (Vec<[f32; 1]>, IRect) {
    let data = (0..40 * 4)
        .map(|i| [if i % 40 < 20 { 0.0 } else { 1.0 }])
        .collect();
    (data, IRect::new(0, 0, 40, 4))
}

fn row(kernel: Kernel, by: f64) -> Vec<f32> {
    let (data, from) = step();
    let (to, out) = scale(&data, from, Affine::scale(by), kernel);
    out[..to.w as usize].iter().map(|v| v[0]).collect()
}

#[test]
fn flat_areas_stay_flat_and_sizes_are_right() {
    for k in [
        Kernel::Bilinear,
        Kernel::Bicubic,
        Kernel::Smoother,
        Kernel::Sharper,
    ] {
        for by in [0.25, 0.5, 2.0, 3.0] {
            let r = row(k, by);
            assert_eq!(r.len(), (40.0 * by) as usize);
            assert!(r[0].abs() < 1e-5 && (r[r.len() - 1] - 1.0).abs() < 1e-5);
        }
    }
}

#[test]
fn the_kernels_differ_in_how_steep_an_edge_they_leave() {
    let steep = |k| {
        let r = row(k, 3.0);
        r.windows(2).map(|w| w[1] - w[0]).fold(0.0f32, f32::max)
    };
    assert!(steep(Kernel::Smoother) < steep(Kernel::Bicubic));
    // The crisper kernel overshoots more beside the edge. What goes past black
    // and white is cut off, so this is a step between two grays.
    let top = |k| {
        let (mut data, from) = step();
        data.iter_mut().for_each(|v| v[0] = v[0] / 2.0 + 0.25);
        let (_, out) = scale(&data, from, Affine::scale(3.0), k);
        out.iter().map(|v| v[0]).fold(0.0f32, f32::max)
    };
    assert!(top(Kernel::Bicubic) + 0.01 < top(Kernel::Sharper));
    assert!(top(Kernel::Smoother) < top(Kernel::Bicubic));
}

#[test]
fn a_layer_edge_between_pixels_is_part_covered() {
    let data = vec![[1.0f32]; 3];
    let map = Affine::scale_non_uniform(0.5, 1.0);
    let (to, out) = scale(&data, IRect::new(0, 0, 3, 1), map, Kernel::Bicubic);
    assert_eq!(to.w, 2);
    assert!((out[0][0] - 1.0).abs() < 1e-6 && (out[1][0] - 0.5).abs() < 1e-6);
}
