//! Type menu commands: warp, text on a path, conversions, find and spelling.

use photogon_core::doc::{LayerKind, PathCmd, TextPath, TextSpec};
use photogon_core::text::{to_shapes, to_work_path};
use photogon_core::vector::pen_of;

use super::Command;
use crate::app::PhotogonApp;
use crate::dialogs::Dialog;
use crate::tools::{text_to_canvas as to_canvas, update_text};

/// Puts the text of layer `id` on a path.
pub fn attach_text(app: &mut PhotogonApp, id: photogon_core::LayerId, commands: Vec<PathCmd>) {
    let Some(layer) = app.tab().and_then(|t| t.doc.layer(id)) else {
        return;
    };
    let LayerKind::Text(spec) = &layer.props.kind else {
        return;
    };
    // The path is in the picture; the text's own line is where the text is.
    let map = to_canvas(layer, spec);
    if map.determinant().abs() < 1e-9 {
        return;
    }
    let back = map.inverse();
    let mut path = pen_of("", &commands);
    path.map(|p| {
        let q = back * kurbo::Point::new(f64::from(p[0]), f64::from(p[1]));
        [q.x as f32, q.y as f32]
    });
    let path = TextPath {
        commands: path.commands(),
        start: 0.0,
        flip: false,
        dynamic: None,
    };
    update_text(app, id, |s| s.on_path = Some(path));
}

/// The active layer is an editable text layer.
fn active_text(app: &PhotogonApp) -> Option<&TextSpec> {
    let layer = app.tab()?.doc.active_layer()?;
    match &layer.props.kind {
        LayerKind::Text(spec) if !layer.props.locks.pixels => Some(spec),
        _ => None,
    }
}

pub fn enabled(command: Command, app: &PhotogonApp) -> bool {
    use Command as C;
    let has_path = || {
        app.tab()
            .and_then(|t| app.tools.pen.current(t))
            .is_some_and(|p| !p.is_empty())
    };
    match command {
        C::FindReplaceText | C::CheckSpelling => app.tab().is_some(),
        C::PasteLorem => app.tools.text.is_some(),
        C::TextAttachPath => active_text(app).is_some() && has_path(),
        C::TextToShape | C::TextToWorkPath => app
            .tab()
            .and_then(|t| t.doc.active_layer())
            .is_some_and(|l| matches!(l.props.kind, LayerKind::Text(_))),
        C::TextDetachPath => active_text(app).is_some_and(|s| s.on_path.is_some()),
        C::TextToPoint => active_text(app).is_some_and(|s| s.box_width.is_some()),
        C::TextToParagraph => active_text(app).is_some_and(|s| s.box_width.is_none()),
        _ => active_text(app).is_some(),
    }
}

impl PhotogonApp {
    pub(super) fn run_type_command(&mut self, command: Command) {
        use Command as C;
        match command {
            C::FindReplaceText => {
                self.dialog = Some(Dialog::Find(Box::default()));
                return;
            }
            C::CheckSpelling => {
                self.dialog = Some(Dialog::Spell(Box::default()));
                return;
            }
            C::PasteLorem => return crate::tools::insert_placeholder(self),
            _ => {}
        }
        let Some(id) = self.tab().and_then(|t| t.doc.active) else {
            return;
        };
        let fonts = self.fonts.clone();
        match command {
            C::TextWarp => self.open_warp_text(),
            C::TextAttachPath => {
                let path = self
                    .tab()
                    .and_then(|t| self.tools.pen.current(t))
                    .filter(|p| !p.is_empty())
                    .map(|p| p.commands());
                if let Some(commands) = path {
                    attach_text(self, id, commands);
                }
            }
            C::TextDetachPath => update_text(self, id, |s| s.on_path = None),
            C::TextToParagraph => update_text(self, id, TextSpec::make_box),
            C::TextToPoint => update_text(self, id, TextSpec::drop_box),
            C::TextToShape => {
                if let Some(tab) = self.tab_mut() {
                    tab.edit("Convert to Shape", |doc| {
                        to_shapes(doc, &mut fonts.library(), id);
                    });
                }
            }
            C::TextToWorkPath => {
                let made = self.tab_mut().is_some_and(|tab| {
                    tab.edit("Create Work Path", |doc| {
                        to_work_path(doc, &mut fonts.library(), id)
                    })
                });
                if !made {
                    self.status = "This text has no outlines to make a path from.".into();
                }
            }
            _ => {}
        }
    }
}
