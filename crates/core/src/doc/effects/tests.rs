//! Reading old styles and the reach of a style.

use super::*;

#[test]
fn a_0_1_0_style_reads_into_lists_and_new_fields_keep_the_old_look() {
    let json = r#"{
        "drop_shadow": {"color":[1,2,3,255],"opacity":0.5,"angle":45.0,"distance":8.0,"size":6.0},
        "outer_glow": null,
        "stroke": {"color":[0,0,255,255],"opacity":0.8,"size":4.0,"position":"Inside"}
    }"#;
    let fx: LayerEffects = serde_json::from_str(json).unwrap_or_default();
    assert_eq!(fx.drop_shadow.len(), 1);
    let s = &fx.drop_shadow[0];
    assert!(s.enabled && !s.global_light);
    assert_eq!(s.blend, crate::blend::BlendMode::Normal);
    assert_eq!((s.spread, s.noise), (0.0, 0.0));
    assert!(fx.outer_glow.is_none() && fx.inner_shadow.is_empty());
    assert_eq!(fx.stroke.len(), 1);
    assert_eq!(fx.stroke[0].fill, StrokeFill::Color);
    assert_eq!(fx.count(), 2);
}

#[test]
fn a_single_object_or_a_list_both_read_and_a_list_is_written() {
    let one = r#"{"drop_shadow":{"color":[0,0,0,255],"opacity":1.0,"angle":0.0,"distance":1.0,"size":1.0}}"#;
    let many = r#"{"drop_shadow":[{"color":[0,0,0,255],"opacity":1.0,"angle":0.0,"distance":1.0,"size":1.0},{"color":[9,9,9,255],"opacity":1.0,"angle":0.0,"distance":2.0,"size":2.0}]}"#;
    let a: LayerEffects = serde_json::from_str(one).unwrap_or_default();
    let b: LayerEffects = serde_json::from_str(many).unwrap_or_default();
    assert_eq!((a.drop_shadow.len(), b.drop_shadow.len()), (1, 2));
    let text = serde_json::to_string(&b).unwrap_or_default();
    assert!(text.contains("\"drop_shadow\":["));
    let again: LayerEffects = serde_json::from_str(&text).unwrap_or_default();
    assert_eq!(again, b);
}

#[test]
fn margin_covers_every_reaching_effect_and_ignores_switched_off_ones() {
    let mut fx = LayerEffects::default();
    assert_eq!(fx.margin(), 0);
    fx.drop_shadow.push(DropShadow {
        distance: 10.0,
        size: 10.0,
        ..DropShadow::default()
    });
    assert_eq!(fx.margin(), 27);
    fx.drop_shadow[0].enabled = false;
    assert_eq!(fx.margin(), 0);
    fx.inner_shadow.push(InnerShadow::inner());
    assert!(fx.margin() > 0, "inner effects blur from beyond the edge");
}
