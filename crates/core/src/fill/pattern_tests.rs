use super::*;

#[test]
fn a_pattern_repeats_and_scales() {
    let tile = Pattern::new(1, "t", 2, 1, vec![[0, 0, 0, 255], [255, 255, 255, 255]]);
    let lib = vec![tile.unwrap_or_else(|| Builtin::Dots.pattern())];
    let fill = PatternFill {
        pattern: PatternRef::Doc(1),
        scale: 200.0,
        ..PatternFill::default()
    };
    let px = fill.render(&lib, IRect::new(0, 0, 8, 1), IRect::new(0, 0, 8, 1));
    let gray: Vec<u8> = px.iter().map(|p| (p[0] * 255.0).round() as u8).collect();
    // Two pixels per tile pixel, the second halfway to the next one, and
    // the tile repeats every four.
    assert_eq!(gray, [0, 128, 255, 128, 0, 128, 255, 128]);
    let moved = PatternFill {
        phase: (1, 0),
        ..fill
    };
    let px = moved.render(&lib, IRect::new(0, 0, 4, 1), IRect::new(0, 0, 8, 1));
    // Shifted right by one, the first column shows the end of the tile.
    let gray: Vec<u8> = px.iter().map(|p| (p[0] * 255.0).round() as u8).collect();
    assert_eq!(gray, [128, 0, 128, 255]);
}

#[test]
fn a_turned_pattern_runs_the_other_way() {
    let tile = Pattern::new(1, "t", 2, 1, vec![[0, 0, 0, 255], [255, 255, 255, 255]]);
    let lib = vec![tile.unwrap_or_else(|| Builtin::Dots.pattern())];
    let fill = PatternFill {
        pattern: PatternRef::Doc(1),
        angle: 90.0,
        ..PatternFill::default()
    };
    let area = IRect::new(0, 0, 4, 4);
    let px = fill.render(&lib, area, area);
    // Upright stripes now lie flat: the same along a row, not down.
    assert!((px[0][0] - px[3][0]).abs() < 1e-4);
    assert!(
        (px[0][0] - px[4][0]).abs() > 0.5,
        "{} {}",
        px[0][0],
        px[4][0]
    );
}

#[test]
fn bad_sizes_are_refused() {
    assert!(Pattern::new(1, "a", 0, 4, vec![]).is_none());
    assert!(Pattern::new(1, "a", 2, 2, vec![[0; 4]; 3]).is_none());
    assert!(
        Pattern::new(
            1,
            "a",
            MAX_PATTERN + 1,
            1,
            vec![[0; 4]; MAX_PATTERN as usize + 1]
        )
        .is_none()
    );
    assert_eq!(Builtin::Bricks.pattern().w, 32);
}
