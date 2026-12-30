//! Settings of adjustments from files: color tables, curves and levels.

use egui::Ui;
use photogon_core::adjust::{Adjustment, Lookup};

use super::adjust_session::Session;

/// Why the last file could not be used.
pub(super) fn note(ui: &mut Ui, s: &Session) {
    if !s.note.is_empty() {
        ui.colored_label(ui.visuals().warn_fg_color, s.note.clone());
    }
}

/// A file with settings of Curves or Levels.
fn load_tones(
    picker: &mut dyn crate::files::FilePicker,
    s: &mut Session,
    a: &mut Adjustment,
) -> bool {
    use photogon_core::io::presets;
    let kinds = match a {
        Adjustment::Curves(_) => [("Curves", &["acv"][..])],
        _ => [("Levels", &["alv"][..])],
    };
    let Some(path) = picker.open_kind(None, &kinds) else {
        return false;
    };
    let bytes = std::fs::read(&path).map_err(|e| e.to_string());
    let made = bytes.and_then(|b| match a {
        Adjustment::Curves(_) => presets::curves(&b).map(Adjustment::Curves),
        _ => presets::levels(&b).map(Adjustment::Levels),
    });
    match made {
        Ok(made) => {
            *a = made;
            s.note.clear();
            true
        }
        Err(why) => {
            s.note = why;
            false
        }
    }
}

/// Answers the Load… button: asks for a table and puts it into `a`.
pub fn answer_load(
    picker: &mut dyn crate::files::FilePicker,
    s: &mut Session,
    a: &mut Adjustment,
) -> bool {
    if !std::mem::take(&mut s.load) {
        return false;
    }
    if matches!(a, Adjustment::Curves(_) | Adjustment::Levels(_)) {
        return load_tones(picker, s, a);
    }
    let Some(path) = picker.open_lookup(None) else {
        return false;
    };
    match Lookup::load(&path) {
        Ok(table) => {
            *a = Adjustment::ColorLookup(table);
            s.note.clear();
            true
        }
        Err(why) => {
            s.note = format!("Could not use that file: {why}");
            false
        }
    }
}
