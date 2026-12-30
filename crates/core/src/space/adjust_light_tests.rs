use super::*;
use crate::adjust::LevelsSet;

fn near(a: Px, b: [f32; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.002)
}

#[test]
fn levels_and_hue_keep_what_is_brighter_than_white() {
    let mut set: LevelsSet = Default::default();
    set[0].white = 128;
    let brighter = rule(&Adjustment::Levels(set))([1.0, 4.0, 0.0, 1.0]);
    assert!(brighter[0] > 1.5 && brighter[1] > 6.0, "{brighter:?}");
    assert_eq!((brighter[2], brighter[3]), (0.0, 1.0));
    let nothing = Adjustment::HueSaturation {
        hue: 0,
        saturation: 0,
        lightness: 0,
        colorize: false,
        ranges: None,
        limits: None,
    };
    assert!(near(rule(&nothing)([8.0, 2.0, 0.5, 1.0]), [8.0, 2.0, 0.5]));
    let up = Adjustment::Exposure {
        stops: 2.0,
        offset: 0.0,
        gamma: 1.0,
    };
    assert_eq!(rule(&up)([2.0, 0.5, 0.0, 1.0]), [8.0, 2.0, 0.0, 1.0]);
}

/// Pixels of files made with Photoshop, before and after.
#[test]
fn it_does_what_was_measured() {
    let turned = rule(&Adjustment::HueSaturation {
        hue: 40,
        saturation: 25,
        lightness: -10,
        colorize: false,
        ranges: None,
        limits: None,
    });
    let red = turned([1.0, 0.0, 0.0, 1.0]);
    assert!(near(red, [1.0477, 0.649, -0.1477]), "{red:?}");
    let filter = rule(&Adjustment::PhotoFilter {
        colour: [246, 194, 0, 255],
        density: 40,
        keep_luminosity: true,
    });
    let blue = filter([0.0, 0.7084, 1.0, 1.0]);
    assert!(near(blue, [0.1542, 0.6896, 0.7317]), "{blue:?}");
    let plain = [[80, 30, -10, 0], [10, 90, 0, 5], [0, 20, 70, 0], [0; 4]];
    let mixed = rule(&Adjustment::ChannelMixer {
        mono: false,
        rows: plain,
        inks: None,
    });
    let red = mixed([1.0, 0.0, 0.0, 1.0]);
    assert!(near(red, [0.7998, 0.1245, 0.0]), "{red:?}");
}
