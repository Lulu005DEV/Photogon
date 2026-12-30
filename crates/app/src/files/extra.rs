//! Revert and Place, and files dropped on the window.

use std::path::Path;

use egui::Context;
use photogon_core::doc::{FramePart, Link};
use photogon_core::{Document, io};

use super::file_name;
use crate::app::PhotogonApp;
use crate::transforming;

impl PhotogonApp {
    /// Reads the file again, as one step that can be undone.
    pub fn revert_tab(&mut self, ctx: &Context, id: u64) {
        let Some((path, options)) = self
            .tabs
            .iter()
            .find(|t| t.id == id)
            .and_then(|t| t.source.clone())
        else {
            return;
        };
        let label = format!("Reverting {}", file_name(&path));
        self.jobs.spawn(ctx, label, move || {
            let result = io::open_with(&path, &options);
            Box::new(move |app: &mut PhotogonApp| match result {
                Ok(loaded) => {
                    let Some(i) = app.tabs.iter().position(|t| t.id == id) else {
                        return;
                    };
                    if i == app.current {
                        app.end_sessions();
                    }
                    let tab = &mut app.tabs[i];
                    tab.edit("Revert", |doc| doc.restore_from(&loaded.doc));
                    let state = tab.history.state();
                    tab.mark_saved(state);
                    app.forget_recovery(id);
                    app.warn("Reverted with some changes", loaded.warnings);
                }
                Err(e) => app.warn("Could not revert", vec![e.to_string()]),
            })
        });
    }

    /// Opens a file and adds it to the current document as a smart object, in
    /// the middle and no larger than the canvas, with the transform box around
    /// it. Layered files are flattened.
    pub fn place_path(&mut self, ctx: &Context, path: std::path::PathBuf, linked: bool) {
        let Some(target) = self.tab().map(|t| t.id) else {
            return;
        };
        let label = format!("Placing {}", file_name(&path));
        self.jobs.spawn(ctx, label, move || {
            let result = io::open(&path);
            Box::new(move |app: &mut PhotogonApp| match result {
                Ok(loaded) => app.place_loaded(target, &path, &loaded, linked),
                Err(e) => app.warn("Could not place the file", vec![e.to_string()]),
            })
        });
    }

    fn place_loaded(&mut self, target: u64, path: &Path, placed: &io::Loaded, linked: bool) {
        let Some(tab) = self.tabs.iter_mut().find(|t| t.id == target) else {
            return;
        };
        let name = file_name(&path.with_extension(""));
        let step = if linked {
            "Place Linked Smart Object"
        } else {
            "Place Embedded Smart Object"
        };
        let framed = tab
            .doc
            .active_layer()
            .filter(|l| l.frame().is_some())
            .map(|l| l.id);
        let id = tab.edit(step, |doc| {
            let id = match framed {
                Some(frame) => {
                    doc.fill_frame(frame, &placed.doc, &name);
                    frame
                }
                None => doc.place_smart(&placed.doc, &name),
            };
            if linked && let Some(source) = doc.source_of(id).map(|s| s.id) {
                doc.set_link(source, Link::to(path));
            }
            id
        });
        tab.chosen.clear();
        tab.doc.active = Some(id);
        self.status = format!("Placed {}", file_name(path));
        if framed.is_some() {
            tab.pick_part(id, FramePart::Content);
        } else if self.tab().map(|t| t.id) == Some(target) {
            transforming::begin(self);
            if let Some(session) = &mut self.transform {
                session.placing = true;
            }
        }
        self.warn("Placed with some changes", placed.warnings.clone());
    }

    /// Opens a picture as a new document whose only layer is a smart object.
    pub(super) fn open_smart(&mut self, ctx: &Context, path: std::path::PathBuf) {
        let label = format!("Opening {}", file_name(&path));
        self.jobs.spawn(ctx, label, move || {
            let result = io::open(&path).map(|loaded| {
                let name = file_name(&path.with_extension(""));
                let picture = &loaded.doc;
                let mut doc = Document::empty(picture.width, picture.height);
                doc.set_depth(picture.depth);
                doc.info = picture.info.clone();
                doc.active = Some(doc.place_smart(picture, &name));
                (doc, name, loaded.warnings)
            });
            Box::new(move |app: &mut PhotogonApp| match result {
                Ok((doc, name, notes)) => {
                    app.add_tab(doc, format!("{name} as Smart Object"), None);
                    app.warn("Opened with some changes", notes);
                }
                Err(e) => app.warn("Could not open the file", vec![e.to_string()]),
            })
        });
    }
}

impl PhotogonApp {
    /// The frame a dropped file goes into: the one under the pointer, or an
    /// empty one that is picked.
    fn frame_for_drop(&self, ctx: &Context) -> Option<photogon_core::LayerId> {
        let tab = self.tab()?;
        let under = ctx.input(|i| i.pointer.latest_pos()).and_then(|p| {
            let at = tab.view.area.contains(p).then(|| tab.view.to_doc(p))?;
            crate::tools::frame_hits::under(&tab.doc, at)
        });
        let picked = tab.doc.active.filter(|&id| tab.doc.is_empty_frame(id));
        under.or(picked)
    }

    /// Opens files dropped on the window, and shows where a drop would land.
    pub fn handle_drops(&mut self, ctx: &Context) {
        let dropped: Vec<std::path::PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_owned())
                .collect()
        });
        if let ([path], Some(frame)) = (&dropped[..], self.frame_for_drop(ctx)) {
            if let Some(tab) = self.tab_mut() {
                tab.doc.active = Some(frame);
                tab.chosen = vec![frame];
            }
            self.place_path(ctx, path.clone(), false);
        } else if !dropped.is_empty() {
            self.open_paths(ctx, dropped);
        }
        if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::unique("drop-hint"),
            ));
            let area = ctx.content_rect().shrink(6.0);
            let stroke = egui::Stroke::new(3.0, crate::theme::accent());
            painter.rect_stroke(area, 8.0, stroke, egui::StrokeKind::Inside);
            let text = if self.frame_for_drop(ctx).is_some() {
                "Drop into the frame"
            } else {
                "Drop to open"
            };
            let font = egui::FontId::proportional(22.0);
            painter.text(
                area.center(),
                egui::Align2::CENTER_CENTER,
                text,
                font,
                crate::theme::accent(),
            );
        }
    }
}
