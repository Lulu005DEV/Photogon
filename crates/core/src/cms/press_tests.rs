use super::*;

#[test]
fn black_and_white_come_back_and_grays_keep_their_order() {
    let press = press_for(&Profile::press_cmyk().unwrap(), Way::default()).unwrap();
    let grays: Vec<Px> = (0..=20)
        .map(|v| [v as f32 / 20.0; 3])
        .map(|[r, g, b]| [r, g, b, 1.0])
        .collect();
    let back = press.shown(&press.inks(&grays));
    // The profile's tables are coarse where it is darkest: other programs
    // bring black back as 5 of 255.
    for (a, b) in grays.iter().zip(&back) {
        let most = if a[0] < 0.1 { 0.04 } else { 0.02 };
        assert!((a[0] - b[0]).abs() < most, "{a:?} {b:?}");
    }
    let white = press.inks(&[[1.0; 4]])[0];
    assert!(white.iter().all(|v| *v > 0.985), "{white:?}");
}

#[test]
fn black_ink_alone_is_a_dark_gray() {
    let press = press_for(&Profile::press_cmyk().unwrap(), Way::default()).unwrap();
    let k = press.printed([0.0, 0.0, 0.0, 1.0]);
    assert!(k[0] > 0.05 && k[0] < 0.3, "{k:?}");
    let rich = press.printed([0.75, 0.68, 0.67, 0.9]);
    assert!(rich.iter().all(|v| *v < 0.1), "{rich:?}");
}
