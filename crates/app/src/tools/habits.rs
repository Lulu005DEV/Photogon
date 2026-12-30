//! Number keys for opacity and flow, and Shift with the bracket keys.

use egui::Key;

use super::Tool;
use crate::app::PhotogonApp;

/// Seconds within which a second number key makes one number of the two.
const TOGETHER: f64 = 0.6;

/// A number key that was pressed.
#[derive(Clone, Copy, Debug)]
pub struct Digit {
    at: f64,
    value: u8,
    /// What it was for: a second digit must be for the same.
    of: (Tool, bool),
    /// It changed layers, so a second digit takes that step back first.
    edited: bool,
}

fn digit(key: Key) -> Option<u8> {
    use Key as K;
    let keys = [
        K::Num0,
        K::Num1,
        K::Num2,
        K::Num3,
        K::Num4,
        K::Num5,
        K::Num6,
        K::Num7,
        K::Num8,
        K::Num9,
    ];
    (0..=9u8)
        .zip(keys)
        .find_map(|(n, k)| (k == key).then_some(n))
}

/// 1 to 9 mean 10% to 90%, and 0 means 100%; two quickly after each other
/// are the number itself.
fn percent(first: Option<u8>, digit: u8) -> f32 {
    f32::from(match (first, digit) {
        (Some(tens), ones) => tens * 10 + ones,
        (None, 0) => 100,
        (None, n) => n * 10,
    }) / 100.0
}

/// Handles a number key. Brush-like tools take opacity, or flow with Shift,
/// and the other way round with the airbrush on; the Gradient tool and the
/// bucket take opacity. Every other tool changes the opacity of the selected
/// layers instead. Returns whether the key was used.
pub fn number(app: &mut PhotogonApp, key: Key, shift: bool, now: f64) -> bool {
    let Some(value) = digit(key) else {
        return false;
    };
    let of = (app.tools.current, shift);
    let last = app.tools.digit.take();
    let first = last.filter(|d| d.of == of && now - d.at < TOGETHER);
    let amount = percent(first.map(|d| d.value), value);
    if first.is_none() {
        app.tools.digit = Some(Digit {
            at: now,
            value,
            of,
            edited: false,
        });
    }
    if let Some(brush) = app.tools.brush_mut() {
        let slot = if shift != brush.build_up {
            &mut brush.flow
        } else {
            &mut brush.opacity
        };
        *slot = amount.max(0.01);
        return true;
    }
    let options = &mut app.tools.options;
    match app.tools.current {
        _ if shift => return false,
        Tool::Gradient => options.gradient_opacity = amount.max(0.01),
        Tool::Fill => options.fill_opacity = amount.max(0.01),
        Tool::Hand | Tool::Zoom | Tool::RotateView => return false,
        _ => return layers(app, amount, first.is_some_and(|d| d.edited)),
    }
    true
}

/// The opacity of the picked layers.
fn layers(app: &mut PhotogonApp, amount: f32, again: bool) -> bool {
    let Some(tab) = app.tab_mut() else {
        return false;
    };
    if again {
        tab.undo();
    }
    let targets = tab.targets();
    let before = tab.history.applied();
    tab.edit("Master Opacity Change", |doc| {
        for id in targets {
            if let Some(layer) = doc.layer_mut(id) {
                layer.props.opacity = amount;
            }
        }
    });
    let edited = tab.history.applied() > before;
    if let Some(digit) = &mut app.tools.digit {
        digit.edited = edited;
    }
    true
}

/// The next size up or down in Photoshop's steps: 1 pixel under 10, then 10
/// to 100, 25 to 200, 50 to 300 and 100 above that.
fn stepped(size: f32, larger: bool) -> f32 {
    let size = size.round();
    // Going down, a size on a border uses the finer step below it.
    let at = if larger { size } else { size - 0.5 };
    let step = match at {
        s if s < 10.0 => 1.0,
        s if s < 100.0 => 10.0,
        s if s < 200.0 => 25.0,
        s if s < 300.0 => 50.0,
        _ => 100.0,
    };
    let next = if larger { size + step } else { size - step };
    next.clamp(1.0, 2000.0)
}

/// `[` and `]` change the brush size. With Shift they change hardness, a
/// quarter at a time.
pub fn bracket(app: &mut PhotogonApp, key: Key, shift: bool) {
    let larger = matches!(key, Key::CloseBracket | Key::CloseCurlyBracket);
    let hardness = shift || matches!(key, Key::OpenCurlyBracket | Key::CloseCurlyBracket);
    let Some(brush) = app.tools.brush_mut() else {
        return;
    };
    if hardness {
        // On to the next quarter, wherever it was before.
        let quarters = brush.hardness * 4.0;
        let next = if larger {
            (quarters + 0.01).floor() + 1.0
        } else {
            (quarters - 0.01).ceil() - 1.0
        };
        brush.hardness = (next / 4.0).clamp(0.0, 1.0);
    } else {
        brush.size = stepped(brush.size, larger);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn walk(from: f32, larger: bool, steps: usize) -> Vec<f32> {
        let mut size = from;
        (0..steps)
            .map(|_| {
                size = stepped(size, larger);
                size
            })
            .collect()
    }

    #[test]
    fn two_digits_are_one_number() {
        assert_eq!(percent(None, 4), 0.4);
        assert_eq!(percent(None, 0), 1.0);
        assert_eq!(percent(Some(4), 5), 0.45);
        assert_eq!(percent(Some(0), 5), 0.05);
        assert_eq!(percent(Some(0), 0), 0.0);
    }

    #[test]
    fn sizes_step_as_in_photoshop() {
        assert_eq!(walk(8.0, true, 4), [9.0, 10.0, 20.0, 30.0]);
        assert_eq!(walk(90.0, true, 3), [100.0, 125.0, 150.0]);
        assert_eq!(walk(175.0, true, 4), [200.0, 250.0, 300.0, 400.0]);
        assert_eq!(walk(400.0, false, 4), [300.0, 250.0, 200.0, 175.0]);
        assert_eq!(walk(125.0, false, 3), [100.0, 90.0, 80.0]);
        assert_eq!(walk(20.0, false, 3), [10.0, 9.0, 8.0]);
        assert_eq!(walk(2.0, false, 3), [1.0, 1.0, 1.0]);
        assert_eq!(walk(1990.0, true, 2), [2000.0, 2000.0]);
    }
}
