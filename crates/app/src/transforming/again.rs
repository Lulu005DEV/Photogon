//! Edit > Transform > Again (Ctrl+Shift+T): the last Free Transform once
//! more. With Alt as well (Ctrl+Alt+Shift+T) it works on a copy: of the
//! selected pixels with a selection, otherwise of the layers.

use photogon_core::LayerId;
use photogon_core::transform::{
    Deform, Quality, free_transform_all, transform_selected_copy, transform_selection,
};

use crate::app::PhotogonApp;

/// Keeps the transform just applied (`None` if nothing changed).
pub fn remember(app: &mut PhotogonApp, done: Option<(Deform, bool)>) {
    if let (Some(done), Some(tab)) = (done, app.tabs.get_mut(app.current)) {
        tab.last_transform = Some(done);
    }
}

pub fn run(app: &mut PhotogonApp, copy: bool) {
    let fonts = app.fonts.clone();
    let Some(tab) = app.tab_mut() else {
        return;
    };
    let Some((map, outline)) = tab.last_transform.clone() else {
        app.status =
            "Transform Again repeats the last Free Transform; there has not been one yet.".into();
        return;
    };
    let ids: Vec<LayerId> = tab
        .linked_targets()
        .into_iter()
        .filter(|&id| tab.doc.can_transform(id))
        .collect();
    let label = if copy {
        "Duplicate and Transform Again"
    } else {
        "Transform Again"
    };
    let done = tab.edit(label, |doc| {
        if outline {
            return transform_selection(doc, map, Quality::Automatic);
        }
        if copy && doc.selection.is_some() {
            return transform_selected_copy(doc, &ids, map, Quality::Automatic);
        }
        let ids = if copy {
            ids.iter().filter_map(|&id| doc.duplicate(id)).collect()
        } else {
            ids
        };
        free_transform_all(doc, &ids, map, Quality::Automatic, &mut fonts.library())
    });
    if !done {
        app.status = "Transform Again: nothing here can be transformed.".into();
    }
}
