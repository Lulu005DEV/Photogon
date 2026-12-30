//! The keys of the Camera Raw window; the same as in Photoshop's.

use egui::{Context, Event, Key, Modifiers};

use super::Answer;
use super::masks::Kind;
use super::session::{Compare, Kit, Pick, Session};
use super::side::PANELS;
use crate::app::PhotogonApp;

pub(super) fn keys(app: &mut PhotogonApp, ctx: &Context) -> Option<Answer> {
    if ctx.egui_wants_keyboard_input() || app.dialog.is_some() {
        return None;
    }
    let s = app.develop.as_mut()?;
    let pressed: Vec<(Key, Modifiers)> = ctx.input(|i| {
        let key = |e: &Event| match e {
            Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => Some((*key, *modifiers)),
            _ => None,
        };
        i.events.iter().filter_map(key).collect()
    });
    // An open list has Escape and Enter for itself, and a focused graph the
    // keys for its points.
    let listing = egui::Popup::is_any_open(ctx);
    let focused = ctx.memory(|m| m.focused().is_some());
    for (key, held) in pressed {
        match key {
            Key::Escape if !listing => {
                if s.pick.take().is_some() || s.mask.adding.take().is_some() {
                    continue;
                }
                return Some(Answer::Cancel);
            }
            Key::Enter if !listing && !focused => {
                return Some(if s.is_raw() {
                    Answer::Open { masks: false }
                } else {
                    Answer::Apply
                });
            }
            Key::O if held.command && s.is_raw() => return Some(Answer::Open { masks: false }),
            _ if held.command => with_ctrl(s, key, held),
            _ => plain(s, key, held, focused),
        }
    }
    None
}

fn with_ctrl(s: &mut Session, key: Key, held: Modifiers) {
    let digits = [
        Key::Num1,
        Key::Num2,
        Key::Num3,
        Key::Num4,
        Key::Num5,
        Key::Num6,
        Key::Num7,
        Key::Num8,
        Key::Num9,
    ];
    match (key, held.shift, held.alt) {
        (Key::Z, true, _) => s.photo_mut().redo(),
        (Key::Z, false, _) => s.photo_mut().undo(),
        (Key::S, true, _) if s.is_raw() => s.new_snapshot(),
        (Key::U, ..) => s.auto(),
        (Key::R, ..) => s.reset(),
        (Key::A, false, _) => s.photos.iter_mut().for_each(|p| p.chosen = true),
        (Key::Num0, _, true) => s.zoom_to(1.0),
        (Key::Num0, ..) => s.fit(),
        (Key::Plus | Key::Equals, ..) => s.zoom_to(s.view.zoom * 1.5),
        (Key::Minus, ..) => s.zoom_to(s.view.zoom / 1.5),
        (Key::ArrowLeft, ..) => s.go(s.at.wrapping_sub(1)),
        (Key::ArrowRight, ..) => s.go(s.at + 1),
        _ => {
            let panel = digits.iter().position(|d| *d == key);
            if let Some(i) = panel.filter(|i| *i < PANELS.len()) {
                s.take_kit(Kit::Edit);
                s.side.open[i] = !s.side.open[i];
            }
        }
    }
}

fn plain(s: &mut Session, key: Key, held: Modifiers, focused: bool) {
    let mask = |s: &mut Session, kind: Kind| {
        // With Shift it goes into the mask that is there.
        let op = (held.shift && s.mask.at.is_some() && kind != Kind::Luminance)
            .then_some(photogon_core::doc::CombineOp::Add);
        s.take_kit(Kit::Mask);
        s.begin_mask(op, kind);
    };
    match (key, held.shift) {
        (Key::E, false) => s.take_kit(Kit::Edit),
        (Key::E, true) => s.take_kit(Kit::RedEye),
        (Key::C, _) => s.take_kit(Kit::Crop),
        (Key::B, _) => s.take_kit(Kit::Heal),
        (Key::M, _) => s.take_kit(Kit::Mask),
        (Key::Z, _) => s.take_kit(Kit::Zoom),
        (Key::H, _) => s.take_kit(Kit::Hand),
        (Key::P, true) => s.take_kit(Kit::Presets),
        (Key::S, true) => s.take_kit(Kit::Snapshots),
        (Key::P, false) | (Key::Backslash, _) => s.before = !s.before,
        (Key::I, _) => {
            s.take_kit(Kit::Edit);
            s.pick = Some(Pick::White);
        }
        (Key::T, true) => {
            s.take_kit(Kit::Edit);
            s.side.open[8] = true;
            s.pick = Some(Pick::Guide);
        }
        (Key::K, _) => mask(s, Kind::Brush),
        (Key::L, _) => mask(s, Kind::Linear),
        (Key::R, _) => mask(s, Kind::Radial),
        (Key::U, true) => mask(s, Kind::Luminance),
        (Key::U, false) => s.clips[0] = !s.clips[0],
        (Key::O, _) => s.clips[1] = !s.clips[1],
        (Key::Y, _) => s.mask.overlay = !s.mask.overlay,
        (Key::V, _) if matches!(s.kit, Kit::Heal | Kit::RedEye) => {
            s.repair.marks = !s.repair.marks;
        }
        (Key::Q, back) => {
            let n = Compare::ALL.len();
            let at = Compare::ALL.iter().position(|c| c.0 == s.compare);
            let step = if back { n - 1 } else { 1 };
            s.compare = Compare::ALL[(at.unwrap_or(0) + step) % n].0;
            s.fitted = true;
            s.laid_out = (0.0, 0.0);
        }
        (Key::X, _) if s.kit == Kit::Crop => s.swap_crop(),
        (Key::X, _) if s.kit == Kit::Mask && held.alt => s.invert_mask(),
        (Key::X, _) if s.kit == Kit::Mask => s.invert_part(),
        (Key::S, false) if held.alt => s.sync(),
        (Key::Slash, _) if s.kit != Kit::Heal => s.strip = !s.strip,
        (Key::OpenBracket, soft) => brush(s, soft, 1.0 / 1.15, -10.0),
        (Key::CloseBracket, soft) => brush(s, soft, 1.15, 10.0),
        (Key::Delete | Key::Backspace, _) if !focused => {
            let _ = match s.kit {
                Kit::Heal | Kit::RedEye => s.drop_repair(),
                Kit::Mask => s.drop_mask(),
                _ => false,
            };
        }
        _ => {}
    }
}

/// Makes the brush in hand larger or softer.
fn brush(s: &mut Session, soft: bool, by: f32, add: f32) {
    let (size, feather, most) = if s.kit == Kit::Mask {
        (&mut s.mask.size, &mut s.mask.feather, 3000.0)
    } else {
        (&mut s.repair.size, &mut s.repair.feather, 1000.0)
    };
    if soft {
        *feather = (*feather + add).clamp(0.0, 100.0);
    } else {
        *size = (*size * by).clamp(2.0, most).round();
    }
}
