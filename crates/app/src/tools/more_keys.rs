//! Keys that work with others held down, or by being held themselves:
//! Shift+Alt with a letter, the page keys, and tool letters that lend a tool
//! for as long as they are down.

use egui::{Context, Event, Key, Modifiers, vec2};

use super::Tool;
use crate::app::PhotogonApp;

/// Seconds a letter must be down for its tool to be lent, not chosen.
const LENT: f64 = 0.5;

/// A tool that was borrowed by pressing its letter.
#[derive(Clone, Copy, Debug)]
pub struct Spring {
    key: Key,
    lent: Tool,
    back: Tool,
    since: f64,
    used: bool,
}

/// Looks at the keys of this frame that the plain tool keys leave out.
pub fn take(app: &mut PhotogonApp, ctx: &Context) {
    let keys: Vec<(Key, Modifiers)> = ctx.input(|i| {
        let down = i.events.iter().filter_map(|e| match e {
            Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => Some((*key, *modifiers)),
            _ => None,
        });
        down.collect()
    });
    for (key, held) in keys {
        if held.alt && held.shift && !held.command {
            app.blend_letter(key);
        } else if !held.alt {
            page(app, key, held);
        }
    }
}

/// Page Up and Page Down move by a screen, with Shift by ten points, and
/// with Ctrl sideways. Home and End go to the corners.
fn page(app: &mut PhotogonApp, key: Key, held: Modifiers) {
    let Some(tab) = app.tab_mut() else {
        return;
    };
    let size = (tab.doc.width as f32, tab.doc.height as f32);
    let view = &mut tab.view;
    let far = |whole: f32| if held.shift { 10.0 } else { whole };
    let back = match key {
        Key::PageUp => 1.0,
        Key::PageDown => -1.0,
        Key::Home if !held.any() => {
            return view.pan(view.area.min - view.to_screen(egui::Pos2::ZERO));
        }
        Key::End if !held.any() => {
            return view.pan(view.area.max - view.to_screen(egui::pos2(size.0, size.1)));
        }
        _ => return,
    };
    view.pan(if held.command {
        vec2(back * far(view.area.width()), 0.0)
    } else {
        vec2(0.0, back * far(view.area.height()))
    });
}

/// A letter has just changed the tool.
pub fn lend(app: &mut PhotogonApp, ctx: &Context, key: Key, back: Tool) {
    app.tools.spring = Some(Spring {
        key,
        lent: app.tools.current,
        back,
        since: ctx.input(|i| i.time),
        used: false,
    });
}

/// Letting go of the letter brings the tool from before back, if the one it
/// lent was used meanwhile or the letter was held for a moment.
pub fn give_back(app: &mut PhotogonApp, ctx: &Context) {
    let Some(mut spring) = app.tools.spring.take() else {
        return;
    };
    if app.tools.current != spring.lent || app.tools.text.is_some() || app.transform.is_some() {
        return;
    }
    let (down, now) = ctx.input(|i| (i.key_down(spring.key), i.time));
    let from_above = app.tab().is_some_and(|t| t.view.birds_eye.is_some());
    spring.used |= from_above || (down && app.tools.pressed);
    if down || app.tools.pressed || from_above {
        app.tools.spring = Some(spring);
    } else if spring.used || now - spring.since > LENT {
        app.tools.select(spring.back);
    }
}

/// `,` and `.`: the brush before and after in the list; with Shift the first
/// and the last. Returns whether the key was used.
pub fn brushes(app: &mut PhotogonApp, key: Key, shift: bool) -> bool {
    let on = key == Key::Period;
    if !on && key != Key::Comma || app.tools.brush_mut().is_none() {
        return false;
    }
    let folders = app.brushes.folders().into_iter();
    let all: Vec<_> = folders.flat_map(|(_, list)| list).collect();
    if all.is_empty() {
        return true;
    }
    let chosen = app.brushes.chosen.as_deref();
    let at = all
        .iter()
        .position(|l| Some(l.preset.name.as_str()) == chosen);
    let last = all.len() - 1;
    let next = match (on, shift, at) {
        (false, true, _) | (true, false, None) => 0,
        (true, true, _) => last,
        (true, false, Some(i)) => (i + 1).min(last),
        (false, false, i) => i.unwrap_or(1).saturating_sub(1),
    };
    let preset = all[next].preset.clone();
    app.use_preset(&preset);
    app.brushes.reveal = true;
    app.status = format!("{} chosen.", preset.name);
    true
}
