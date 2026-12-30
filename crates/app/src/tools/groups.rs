//! The tool strip's groups: tools that share a letter sit in one place, and
//! the strip shows the one you used last, with the rest in a flyout. The
//! Adjustment Brush has the letter of the Frame tool but its own place.

use std::collections::HashMap;

use egui::Key;

use super::Tool;
use crate::settings::ToolbarPrefs;

#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub key: Key,
    /// What the settings call it: its letter, mostly.
    pub name: &'static str,
    /// The tools of the group that are on the strip, in strip order.
    pub tools: Vec<Tool>,
}

impl Tool {
    /// The tool with this name. Settings from before a tool stopped being
    /// "(basic)", or began to be, still find it.
    pub fn from_label(label: &str) -> Option<Self> {
        let plain = |name: &'static str| name.strip_suffix(" (basic)").unwrap_or(name);
        let wanted = label.strip_suffix(" (basic)").unwrap_or(label);
        Self::ALL
            .iter()
            .copied()
            .find(|t| plain(t.label()) == wanted)
    }
}

/// The group a tool belongs to.
fn place(tool: Tool, key: Key) -> &'static str {
    match tool {
        Tool::AdjustBrush => "Adjustment Brush",
        _ => key.name(),
    }
}

/// Every group in the standard order with all its tools.
pub fn standard() -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    for &tool in Tool::ALL {
        let Some(key) = tool.key() else {
            continue;
        };
        let name = place(tool, key);
        match groups.iter_mut().find(|g| g.name == name) {
            Some(g) => g.tools.push(tool),
            None => groups.push(Group {
                key,
                name,
                tools: vec![tool],
            }),
        }
    }
    groups
}

/// The groups as the strip shows them, and the tools taken off it.
pub fn arranged(prefs: &ToolbarPrefs) -> (Vec<Group>, Vec<Tool>) {
    let all = standard();
    let named = |name: &String| all.iter().find(|g| g.name == *name);
    let mut ordered: Vec<&Group> = prefs.order.iter().filter_map(named).collect();
    for g in &all {
        if !ordered.contains(&g) {
            ordered.push(g);
        }
    }
    let groups = ordered
        .into_iter()
        .map(|g| Group {
            key: g.key,
            name: g.name,
            tools: g
                .tools
                .iter()
                .copied()
                .filter(|t| !prefs.is_hidden(t.label()))
                .collect(),
        })
        .filter(|g| !g.tools.is_empty())
        .collect();
    let extras = Tool::ALL
        .iter()
        .copied()
        .filter(|t| prefs.is_hidden(t.label()))
        .collect();
    (groups, extras)
}

/// The tool a group's button shows: the current one if it is in the group,
/// else the one used last, else the first.
pub fn face(group: &Group, current: Tool, last: &HashMap<Key, Tool>) -> Tool {
    if group.tools.contains(&current) {
        return current;
    }
    last.get(&group.key)
        .copied()
        .filter(|t| group.tools.contains(t))
        .unwrap_or(group.tools[0])
}

/// Puts a tool on the strip or takes it off.
pub fn set_shown(prefs: &mut ToolbarPrefs, tool: Tool, shown: bool) {
    prefs.hidden.retain(|n| n != tool.label());
    if !shown {
        prefs.hidden.push(tool.label().to_owned());
    }
}

/// Moves a group one place up or down in the order.
pub fn move_group(prefs: &mut ToolbarPrefs, name: &str, up: bool) {
    prefs.order = standard_order(prefs);
    let Some(at) = prefs.order.iter().position(|n| *n == name) else {
        return;
    };
    let to = if up { at.checked_sub(1) } else { Some(at + 1) };
    if let Some(to) = to.filter(|&i| i < prefs.order.len()) {
        prefs.order.swap(at, to);
    }
}

/// The order the strip shows now, written out in full.
fn standard_order(prefs: &ToolbarPrefs) -> Vec<String> {
    let all = standard();
    let mut order: Vec<String> = prefs
        .order
        .iter()
        .filter(|n| all.iter().any(|g| g.name == **n))
        .cloned()
        .collect();
    for g in &all {
        if !order.iter().any(|n| n == g.name) {
            order.push(g.name.to_owned());
        }
    }
    order
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_is_in_exactly_one_group() {
        let groups = standard();
        let total: usize = groups.iter().map(|g| g.tools.len()).sum();
        assert_eq!(total, Tool::ALL.len());
        assert!(groups.len() < Tool::ALL.len() / 2, "tools share places");
    }

    #[test]
    fn hiding_a_tool_moves_it_to_the_extras_and_an_empty_group_goes() {
        let mut prefs = ToolbarPrefs::default();
        set_shown(&mut prefs, Tool::Wand, false);
        let (groups, extras) = arranged(&prefs);
        assert_eq!(extras, vec![Tool::Wand]);
        let w = groups.iter().find(|g| g.key == Key::W).unwrap();
        assert!(!w.tools.contains(&Tool::Wand));
        // Hide the whole Move group (two tools): the group is gone.
        set_shown(&mut prefs, Tool::Move, false);
        set_shown(&mut prefs, Tool::Artboard, false);
        let (groups, _) = arranged(&prefs);
        assert!(groups.iter().all(|g| g.key != Key::V));
        set_shown(&mut prefs, Tool::Move, true);
        assert!(arranged(&prefs).0.iter().any(|g| g.key == Key::V));
    }

    #[test]
    fn groups_move_and_unknown_names_are_ignored() {
        let mut prefs = ToolbarPrefs {
            order: vec!["Nonsense".into()],
            ..ToolbarPrefs::default()
        };
        let first = arranged(&prefs).0[0].name;
        move_group(&mut prefs, first, false);
        let after = arranged(&prefs).0;
        assert_eq!(after[1].name, first);
        move_group(&mut prefs, first, true);
        assert_eq!(arranged(&prefs).0[0].name, first);
        move_group(&mut prefs, first, true);
        assert_eq!(arranged(&prefs).0[0].name, first, "the top stays the top");
    }

    #[test]
    fn the_face_follows_the_current_tool_then_the_last_used() {
        let groups = standard();
        let m = groups.iter().find(|g| g.key == Key::M).unwrap();
        let none = HashMap::new();
        assert_eq!(face(m, Tool::Move, &none), Tool::RectSelect);
        assert_eq!(face(m, Tool::EllipseSelect, &none), Tool::EllipseSelect);
        let last = HashMap::from([(Key::M, Tool::SingleRow)]);
        assert_eq!(face(m, Tool::Move, &last), Tool::SingleRow);
        let gone = HashMap::from([(Key::M, Tool::Brush)]);
        assert_eq!(face(m, Tool::Move, &gone), Tool::RectSelect);
    }

    #[test]
    fn the_adjustment_brush_has_a_place_of_its_own() {
        let groups = standard();
        let of = |t: Tool| groups.iter().find(|g| g.tools.contains(&t)).unwrap();
        assert_eq!(of(Tool::AdjustBrush).tools, vec![Tool::AdjustBrush]);
        assert_eq!(of(Tool::AdjustBrush).key, of(Tool::Frame).key);
        assert_eq!(of(Tool::PathSelect).tools[0], Tool::PathSelect);
        assert_eq!(
            groups.iter().find(|g| g.key == Key::W).unwrap().tools[0],
            Tool::ObjectSelect
        );
    }

    #[test]
    fn labels_find_their_tools() {
        for &t in Tool::ALL {
            assert_eq!(Tool::from_label(t.label()), Some(t));
        }
        assert_eq!(Tool::from_label("Nothing"), None);
    }
}
