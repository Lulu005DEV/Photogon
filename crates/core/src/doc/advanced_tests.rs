use super::*;

#[test]
fn range_weights_at_known_values() {
    assert_eq!(BlendRange::FULL.weight(0.0), 1.0);
    assert_eq!(BlendRange::FULL.weight(1.0), 1.0);
    let hard = BlendRange {
        lo: 100,
        lo_soft: 100,
        hi_soft: 200,
        hi: 200,
    };
    assert_eq!(hard.weight(99.0 / 255.0), 0.0);
    assert_eq!(hard.weight(100.0 / 255.0), 1.0);
    assert_eq!(hard.weight(200.0 / 255.0), 1.0);
    assert_eq!(hard.weight(201.0 / 255.0), 0.0);
    let soft = BlendRange {
        lo: 100,
        lo_soft: 200,
        hi_soft: 255,
        hi: 255,
    };
    assert!((soft.weight(150.0 / 255.0) - 0.5).abs() < 1e-5);
    assert_eq!(soft.weight(50.0 / 255.0), 0.0);
    assert_eq!(soft.weight(220.0 / 255.0), 1.0);
}

#[test]
fn channels_multiply_and_transparent_backdrop_is_skipped() {
    let mut b = BlendIf::default();
    b.this[1] = BlendRange {
        lo: 128,
        lo_soft: 128,
        hi_soft: 255,
        hi: 255,
    };
    b.under[0] = b.this[1];
    let red = |r: f32| [0.3 * r, r, 0.0, 0.0, 1.0];
    assert_eq!(b.weight(red(1.0), Some([1.0; 5])), 1.0);
    assert_eq!(b.weight(red(0.2), Some([1.0; 5])), 0.0);
    assert_eq!(b.weight(red(1.0), Some([0.1; 5])), 0.0);
    assert_eq!(b.weight(red(1.0), None), 1.0);
}

#[test]
fn old_files_without_the_field_read_as_default() {
    let parsed = serde_json::from_str::<Advanced>("{}");
    assert!(parsed.is_ok_and(|a| a.is_default()));
}
