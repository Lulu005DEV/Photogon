//! Ready-made looks for the Adjustments panel: each is one adjustment, or a
//! few that go on top of each other. The recipes are Photogon's own.

use super::{Adjustment, LevelsChannel};

pub struct Look {
    pub name: &'static str,
    /// Bottom first.
    pub layers: Vec<Adjustment>,
}

fn contrast(brightness: i32, contrast: i32) -> Adjustment {
    Adjustment::BrightnessContrast {
        brightness,
        contrast,
        legacy: false,
    }
}

fn vibrance(vibrance: i32, saturation: i32) -> Adjustment {
    Adjustment::Vibrance {
        vibrance,
        saturation,
    }
}

fn filter(colour: [u8; 3], density: i32) -> Adjustment {
    Adjustment::PhotoFilter {
        colour: [colour[0], colour[1], colour[2], 255],
        density,
        keep_luminosity: true,
    }
}

/// Blacks lifted and whites lowered, for a washed-out print.
fn faded(out_black: u8, out_white: u8) -> Adjustment {
    let mut channels = [LevelsChannel::default(); 5];
    channels[0].out_black = out_black;
    channels[0].out_white = out_white;
    Adjustment::Levels(channels)
}

fn gray(weights: [i32; 3], others: [i32; 3], tint: Option<[u8; 4]>) -> Adjustment {
    Adjustment::BlackWhite {
        weights,
        others: Some(others),
        tint,
    }
}

pub fn looks() -> Vec<Look> {
    let look = |name, layers| Look { name, layers };
    vec![
        look("Brighter", vec![contrast(25, 5)]),
        look("Punchy", vec![contrast(0, 30), vibrance(30, 5)]),
        look("Soft and faded", vec![faded(28, 238), vibrance(-15, -5)]),
        look("Evening warmth", vec![filter([255, 150, 40], 30)]),
        look("Morning cool", vec![filter([40, 140, 255], 25)]),
        look(
            "Black and white, bold",
            vec![gray([60, 40, 10], [80, 30, 60], None), contrast(0, 35)],
        ),
        look(
            "Black and white, soft",
            vec![gray([40, 45, 35], [60, 60, 60], None)],
        ),
        look(
            "Brown print",
            vec![gray([40, 40, 20], [60, 60, 80], Some([172, 122, 51, 255]))],
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_look_changes_a_mid_tone_and_names_are_unique() {
        let looks = looks();
        for (i, look) in looks.iter().enumerate() {
            let mut px = [0.55, 0.4, 0.3, 1.0];
            for a in &look.layers {
                px = a.mapper().map(px);
            }
            let moved = px
                .iter()
                .zip([0.55, 0.4, 0.3])
                .any(|(a, b)| (a - b).abs() > 0.01);
            assert!(moved, "{} does something", look.name);
            assert!(looks[..i].iter().all(|l| l.name != look.name));
        }
    }
}
