//! Loading and saving Photogon's own files of actions.

use photogon_core::automate::ActionFile;

use crate::app::PhotogonApp;

const KINDS: &[(&str, &[&str])] = &[("Photogon actions", &["json"])];

pub fn load(app: &mut PhotogonApp) {
    let Some(path) = app.picker.open_kind(None, KINDS) else {
        return;
    };
    let read = std::fs::read_to_string(&path)
        .map_err(|e| format!("cannot read the file: {e}"))
        .and_then(|text| ActionFile::from_json(&text));
    match read {
        Ok(file) => {
            let n = file.actions.len();
            app.settings.actions.extend(file.actions);
            app.status = format!(
                "Added {n} action(s) from {}.",
                crate::files::file_name(&path)
            );
        }
        Err(why) => app.status = format!("Could not load actions: {why}."),
    }
}

pub fn save(app: &mut PhotogonApp) {
    let Some(path) = app.picker.save(None, "Actions.json", KINDS) else {
        return;
    };
    let text = ActionFile::new(app.settings.actions.clone()).to_json();
    app.status = match std::fs::write(&path, text) {
        Ok(()) => format!("Saved {} action(s).", app.settings.actions.len()),
        Err(e) => format!("Could not save the actions: {e}."),
    };
}
