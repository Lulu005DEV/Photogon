//! Keyboard handling.

use egui::{Context, Event, Key, KeyboardShortcut};

use super::{Command, exact, paste_image};
use crate::app::PhotogonApp;
use crate::tools::handle_key;

pub fn handle_shortcuts(app: &mut PhotogonApp, ctx: &Context) {
    crate::panels::curve_keys::take(ctx);
    let previous = crate::panels::adjusting::owns_backslash(app, ctx);
    // Typing in a text field or an open dialog takes priority.
    if ctx.egui_wants_keyboard_input() || app.dialog.is_some() || crate::color_picker::is_open(ctx)
    {
        return;
    }
    // While text is being typed on the canvas the letters belong to it, and
    // so do the keys of the editor itself; Ctrl shortcuts that cannot clash
    // (Save, New...) still work.
    let typing = app.tools.text.is_some();
    if typing {
        crate::tools::text_keys::take(app, ctx);
    }
    // Delete belongs to the Pen tool while it is selected (it removes an
    // anchor), to a waiting gradient (it removes the chosen colour stop) and
    // to Slice Select with a slice chosen.
    let pen = crate::tools::pen_uses_paths(app.tools.current)
        || app.gradient.is_some()
        || crate::tools::gradient_owns_delete(app)
        || crate::tools::slicing::owns_delete(app);
    let table: Vec<(KeyboardShortcut, Command)> = app
        .keymap
        .table()
        .into_iter()
        .filter(|&(_, c)| !(pen && matches!(c, Command::Clear | Command::DeleteLayer)))
        .filter(|&(_, c)| !(previous && c == Command::MaskOverlay))
        .filter(|(s, _)| !typing || (s.modifiers.command && !EDITOR_KEYS.contains(&s.logical_key)))
        .collect();
    let hits: Vec<Command> = ctx.input_mut(|input| {
        table
            .iter()
            // A key goes to the first command bound to it that can run now, so
            // Delete clears a selection, or else deletes the layer.
            .filter(|(s, c)| exact::pressed(input, s) && c.enabled(app) && exact::consume(input, s))
            .map(|(_, c)| *c)
            .collect()
    });
    for command in hits {
        app.run(ctx, command);
    }
    if app.jobs.is_busy() {
        // What cannot run while something is worked out waits for its end.
        let waiting = |(s, _): &&(KeyboardShortcut, Command)| ctx.input(|i| exact::pressed(i, s));
        while let Some((key, _)) = table.iter().find(waiting) {
            ctx.input_mut(|input| exact::consume(input, key));
            let same = table.iter().filter(|(s, _)| s == key);
            app.keep_for_later(same.map(|(_, c)| *c).collect());
        }
    }
    if !typing {
        clipboard_events(app, ctx);
        crate::tools::more_keys::take(app, ctx);
        tool_keys(app, ctx);
        crate::tools::more_keys::give_back(app, ctx);
    }
}

/// Keys the text editor needs for itself even with Ctrl held.
const EDITOR_KEYS: [Key; 8] = [
    Key::A,
    Key::C,
    Key::X,
    Key::V,
    Key::Z,
    Key::Y,
    Key::Enter,
    Key::Backspace,
];

/// Single keys that pick or adjust tools.
fn tool_keys(app: &mut PhotogonApp, ctx: &Context) {
    let keys = ctx.input(|input| {
        input
            .events
            .iter()
            .filter_map(|e| match e {
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    repeat,
                    ..
                } if !modifiers.command && !modifiers.alt => Some((*key, modifiers.shift, *repeat)),
                _ => None,
            })
            .collect::<Vec<_>>()
    });
    for (key, shift, repeat) in keys {
        let before = app.tools.current;
        handle_key(app, ctx, key, shift);
        if app.tools.current != before && !repeat && !shift {
            crate::tools::more_keys::lend(app, ctx, key, before);
        }
    }
}

/// The window system reports Ctrl+C, X and V as clipboard events.
fn clipboard_events(app: &mut PhotogonApp, ctx: &Context) {
    let events = ctx.input(|i| i.events.clone());
    for event in events {
        match event {
            Event::Copy => app.run(ctx, Command::Copy),
            Event::Cut => app.run(ctx, Command::Cut),
            Event::Paste(_) => app.run(ctx, Command::Paste),
            Event::PasteImage(image) => paste_image(app, ctx, &image),
            _ => {}
        }
    }
}
