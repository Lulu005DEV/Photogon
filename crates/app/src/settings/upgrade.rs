//! Reading a settings file, including one written by an older version.

use serde::Deserialize;
use serde_json::Value;

use super::{LookPrefs, Settings};
use crate::theme::Shade;
use crate::tools::Tool;
use crate::tools::tool_presets;
use crate::tools::tool_presets_old::split_presets;

/// The settings files of today; see `defaults_since`.
pub const EDITION: u32 = 1;

/// The settings in `text`, with tool options from before 0.3 put in today's
/// terms.
pub fn read(text: &str) -> serde_json::Result<Settings> {
    let mut all: Value = serde_json::from_str(text)?;
    if all.get("look").is_none() {
        looks_before(&mut all);
    }
    defaults_since(&mut all);
    if let Some(Value::Object(tools)) = all.get_mut("tools") {
        *tools = tool_presets::modern(tools);
    }
    if let Some(Value::Object(presets)) = all.get_mut("tool_presets") {
        split_presets(presets);
    }
    for part in ["tool_presets", "tool_brushes", "tool_keys", "toolbar"] {
        if let Some(part) = all.get_mut(part) {
            renamed(part);
        }
    }
    serde_json::from_value(all)
}

/// A file holds every setting, also those nobody chose. Where a default is
/// another one now, a file from before gets it once.
fn defaults_since(all: &mut Value) {
    let edition = all.get("edition").and_then(Value::as_u64).unwrap_or(0);
    if edition < 1 {
        // 0.4.1: orange again in place of the blue of 0.4.0, and the handles
        // on what is selected are always there.
        if let Some(color) = all.pointer_mut("/look/highlight")
            && color == "Blue"
        {
            *color = "Ember".into();
        }
        if let Some(shown) = all.pointer_mut("/tools/transform/controls") {
            *shown = true.into();
        }
    }
    if let Some(all) = all.as_object_mut() {
        all.insert("edition".to_owned(), EDITION.into());
    }
}

/// Up to 0.3.5 a slider said how bright the interface was.
fn looks_before(all: &mut Value) {
    let Some(brightness) = all.get("brightness").and_then(Value::as_f64) else {
        return;
    };
    let look = LookPrefs {
        theme: Shade::of_slider(brightness as f32),
        ..LookPrefs::default()
    };
    if let (Some(all), Ok(look)) = (all.as_object_mut(), serde_json::to_value(look)) {
        all.insert("look".to_owned(), look);
    }
}

/// The name of a tool as it is now, if it has stopped being "(basic)".
fn grown(name: &str) -> Option<&str> {
    let plain = name.strip_suffix(" (basic)")?;
    Tool::ALL
        .iter()
        .any(|t| t.label() == plain)
        .then_some(plain)
}

/// Brings the names of tools up to date, wherever they stand.
fn renamed(v: &mut Value) {
    match v {
        Value::String(name) => {
            if let Some(plain) = grown(name) {
                *name = plain.to_owned();
            }
        }
        Value::Array(all) => all.iter_mut().for_each(renamed),
        Value::Object(all) => {
            let old: Vec<String> = all.keys().filter(|k| grown(k).is_some()).cloned().collect();
            for key in old {
                if let (Some(plain), Some(v)) = (grown(&key), all.remove(&key)) {
                    all.insert(plain.to_owned(), v);
                }
            }
            all.values_mut().for_each(renamed);
        }
        _ => {}
    }
}

/// An action written by another version may hold a step this one does not
/// know; that action is dropped rather than making the whole file unreadable.
pub(super) fn lenient_actions<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Vec<photogon_core::automate::Action>, D::Error> {
    let raw = Vec::<serde_json::Value>::deserialize(d)?;
    Ok(raw
        .into_iter()
        .filter_map(|v| serde_json::from_value(v).ok())
        .collect())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use photogon_core::paint::{SampleFrom, Scope};

    use super::*;

    #[test]
    fn tools_that_stopped_being_basic_keep_their_keys_and_brushes() {
        let old = r#"{"tool_keys":{"Mixer Brush (basic)":"Shift+X"},
            "toolbar":{"hidden":["Background Eraser (basic)","Remove (basic)"]}}"#;
        let s = read(old).unwrap();
        assert_eq!(s.tool_keys["Mixer Brush"], "Shift+X");
        assert_eq!(s.toolbar.hidden, ["Background Eraser", "Remove (basic)"]);
    }

    #[test]
    fn the_old_brightness_becomes_a_theme() {
        let of = |v: &str| read(&format!("{{\"brightness\":{v}}}")).unwrap().look.theme;
        assert_eq!(of("0.05"), Shade::Darkest);
        assert_eq!((of("0.25"), of("0.9")), (Shade::Dark, Shade::Dark));
        assert!(read("{}").unwrap().look.task_bar);
    }

    #[test]
    fn a_file_of_0_4_0_gets_the_new_defaults_once() {
        use crate::theme::Highlight;
        let old = r#"{"look":{"theme":"Darkest","highlight":"Blue"},
            "tools":{"transform":{"link":false,"controls":false}}}"#;
        let mut s = read(old).unwrap();
        assert_eq!(
            (s.look.theme, s.look.highlight),
            (Shade::Darkest, Highlight::Ember)
        );
        assert!(s.tools.transform.controls && !s.tools.transform.link);
        // Whoever chooses blue from now on keeps it.
        s.look.highlight = Highlight::Blue;
        s.tools.transform.controls = false;
        let again = read(&s.to_json()).unwrap();
        assert_eq!(again.look.highlight, Highlight::Blue);
        assert!(!again.tools.transform.controls);
    }

    #[test]
    fn the_old_tick_boxes_become_a_choice_of_layers() {
        let old = r#"{"tools":{"sample_all_layers":false,"clone_all_layers":true,
            "stamp":{"size":77.0}}}"#;
        let s = read(old).unwrap();
        assert_eq!(s.tools.sample_scope, Scope::LAYER);
        assert_eq!(s.tools.clone_scope.from, SampleFrom::All);
        assert_eq!((s.tools.stamp.size, s.tools.heal.size), (77.0, 77.0));
        // A file of this version goes through unchanged.
        let again = read(&s.to_json()).unwrap();
        assert_eq!(again.to_json(), s.to_json());
        assert!(read("not json").is_err());
    }
}
