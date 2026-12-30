//! Photoshop's formatting keys while text is being typed.

use egui::{Context, Event, Key, Modifiers};
use photogon_core::doc::{AutoKern, Caps, CharStyle, Script, TextAlign};
use photogon_core::text::names;

use super::format::{self, Change, Shown};
use crate::app::PhotogonApp;
use crate::panels::type_fields::Measure;

/// Points a size, line spacing or baseline changes by at one press.
const STEP: f64 = 2.0;
/// Thousandths of an em for tracking and kerning.
const SPACE: f32 = 20.0;

/// Bold and Italic: the family's own face when it has one, else faux.
fn face(shown: &Shown, bold: bool, italic: bool) -> CharStyle {
    let v = &shown.view;
    let now = names::face(&v.family, &v.face, v.bold, v.italic);
    let (was_bold, was_italic) = now.map_or((v.bold, v.italic), |c| {
        (c.face.bold() || c.faux_bold, c.face.italic || c.faux_italic)
    });
    CharStyle {
        face: Some(String::new()),
        bold: Some(was_bold != bold),
        italic: Some(was_italic != italic),
        ..CharStyle::default()
    }
}

fn aligned(align: TextAlign) -> Change {
    Change {
        align: Some(align),
        ..Change::default()
    }
}

/// What a key press asks for, or `None` if it is not one of these keys.
fn change(app: &PhotogonApp, shown: &Shown, key: Key, m: Modifiers) -> Option<Change> {
    let s = &shown.style;
    let measure = Measure::of(app);
    // Ctrl+Alt with an arrow, or Alt with the size keys: five times as much.
    let much = m.alt && m.command;
    let times = if much { 5.0 } else { 1.0 };
    let step = (STEP / 72.0 * measure.dpi) as f32 * times;
    let flip = |v: Option<bool>| Some(!v.unwrap_or(false));
    let caps = |to: Caps| {
        let on = s.caps.unwrap_or_default() == to;
        Some(if on { Caps::Normal } else { to })
    };
    let script = |to: Script| {
        let on = s.script.unwrap_or_default() == to;
        Some(if on { Script::Normal } else { to })
    };
    let mut c = CharStyle::default();
    let size = shown.view.size;
    match (m.command, m.shift, m.alt, key) {
        (true, true, false, Key::B) => c = face(shown, true, false),
        (true, true, false, Key::I) => c = face(shown, false, true),
        (true, true, false, Key::U) => c.underline = flip(s.underline),
        (true, true, false, Key::Slash | Key::Questionmark) => c.strike = flip(s.strike),
        (true, true, false, Key::K) => c.caps = caps(Caps::All),
        (true, true, false, Key::H) => c.caps = caps(Caps::Small),
        (true, true, false, Key::Plus | Key::Equals) => c.script = script(Script::Super),
        (true, true, true, Key::Plus | Key::Equals) => c.script = script(Script::Sub),
        (true, true, false, Key::Q) => c.tracking = Some(0.0),
        (true, true, false, Key::X) => c.h_scale = Some(1.0),
        (true, true, true, Key::X) => c.v_scale = Some(1.0),
        // No leading of its own: the automatic one.
        (true, true, true, Key::A) => c.leading = Some(0.0),
        (true, true, _, Key::Period) => c.size = Some(size + step),
        (true, true, _, Key::Comma) => c.size = Some((size - step).max(0.5)),
        (true, true, false, Key::L) => return Some(aligned(TextAlign::Left)),
        (true, true, false, Key::C) => return Some(aligned(TextAlign::Center)),
        (true, true, false, Key::R) => return Some(aligned(TextAlign::Right)),
        (true, true, false, Key::J) => return Some(aligned(TextAlign::JustifyLeft)),
        (true, true, false, Key::F) => return Some(aligned(TextAlign::JustifyAll)),
        (_, false, true, Key::ArrowUp | Key::ArrowDown) => {
            let auto = size * shown.spec.leading;
            let now = s.leading.filter(|&l| l > 0.0).unwrap_or(auto);
            let by = if key == Key::ArrowUp { -step } else { step };
            c.leading = Some((now + by).max(0.1));
        }
        (_, true, true, Key::ArrowUp | Key::ArrowDown) => {
            let by = if key == Key::ArrowUp { step } else { -step };
            c.baseline = Some(s.baseline.unwrap_or(0.0) + by);
        }
        (_, false, true, Key::ArrowLeft | Key::ArrowRight) => {
            let by = if key == Key::ArrowRight {
                times
            } else {
                -times
            } * SPACE;
            let chosen = app.tools.text.as_ref().is_some_and(|t| t.has_selection());
            if chosen {
                c.tracking = Some(s.tracking.unwrap_or(0.0) + by);
            } else {
                return None;
            }
        }
        _ => return None,
    }
    Some(Change {
        chars: c,
        ..Change::default()
    })
}

/// Alt+arrows with only a caret change the space at the caret.
fn kern_at_caret(app: &mut PhotogonApp, key: Key, much: bool) -> bool {
    let Some((id, at)) = app
        .tools
        .text
        .as_ref()
        .filter(|s| !s.has_selection())
        .map(|s| (s.layer, s.caret))
    else {
        return false;
    };
    let by = match key {
        Key::ArrowRight => SPACE,
        Key::ArrowLeft => -SPACE,
        _ => return false,
    };
    let by = if much { by * 5.0 } else { by };
    super::update_text(app, id, |spec| {
        let end = spec.char_count();
        if at == 0 || at >= end {
            return;
        }
        let now = spec.filled_at(at).kerning.unwrap_or(0.0);
        // Only this letter: the one after it keeps the style it has.
        let patch = CharStyle {
            kerning: Some(now + by),
            auto_kern: Some(AutoKern::Metrics),
            ..CharStyle::default()
        };
        spec.style_range(at..at + 1, &patch);
    });
    true
}

/// Takes these keys out of the frame's input before anything else sees them.
pub fn take(app: &mut PhotogonApp, ctx: &Context) {
    let presses: Vec<(usize, Key, Modifiers)> = ctx.input(|i| {
        i.events
            .iter()
            .enumerate()
            .filter_map(|(n, e)| match e {
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => Some((n, *key, *modifiers)),
                _ => None,
            })
            .collect()
    });
    let mut used = Vec::new();
    for (n, key, m) in presses {
        let Some(shown) = format::shown(app) else {
            return;
        };
        if (m.command, m.shift, m.alt, key) == (true, true, true, Key::H) {
            format::paragraph(app, shown.id, |p| p.hyphenate = !p.hyphenate);
            used.push(n);
        } else if let Some(c) = change(app, &shown, key, m) {
            format::apply(app, shown.id, &c);
            used.push(n);
        } else if m.alt && !m.shift && kern_at_caret(app, key, m.command) {
            used.push(n);
        }
    }
    ctx.input_mut(|i| {
        let mut n = 0;
        i.events.retain(|_| {
            n += 1;
            !used.contains(&(n - 1))
        });
    });
}
