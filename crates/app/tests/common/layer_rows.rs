//! A picture with a few layers, and finding their rows in the panel.

#![allow(dead_code, clippy::unwrap_used)]

use egui::{Pos2, Rect, Role, pos2};
use egui_kittest::kittest::Queryable;
use photogon::workspace::layout::PanelId;
use photogon_core::{IRect, Layer, LayerId};

use super::{App, only_panel, settle, with_document};

const RED: [u8; 4] = [200, 0, 0, 255];

fn add(h: &mut App, name: &str, rect: IRect) -> LayerId {
    let tab = h.state_mut().tab_mut().unwrap();
    let mut layer = Layer::raster(tab.doc.allocate_id(), name);
    layer.write_canvas8(rect, &vec![RED; rect.area()]);
    tab.doc.insert_above_active(layer)
}

/// "One", "Two" and "Three" over a Background, with only the Layers panel.
pub fn picture() -> (App, [LayerId; 3]) {
    let mut h = with_document(640, 420);
    let doc = &mut h.state_mut().tab_mut().unwrap().doc;
    doc.make_bottom_background();
    let ids = [
        add(&mut h, "One", IRect::new(10, 10, 300, 300)),
        add(&mut h, "Two", IRect::new(200, 100, 300, 300)),
        add(&mut h, "Three", IRect::new(400, 200, 100, 100)),
    ];
    only_panel(&mut h, PanelId::Layers);
    settle(&mut h);
    (h, ids)
}

pub fn rect(h: &App, label: &str) -> Rect {
    h.get_by_role_and_label(Role::Button, label).rect()
}

/// The empty part of a row, right of the name.
pub fn blank(h: &App, name: &str) -> Pos2 {
    let row = rect(h, &format!("Row of {name}"));
    pos2(row.right() - 40.0, row.center().y)
}

pub fn targets(h: &App) -> Vec<LayerId> {
    h.state().tab().unwrap().targets()
}
