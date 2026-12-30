//! Live previews of slow operations. Only the newest request is computed. A
//! filter shows the part of the picture that is in view first; the rest
//! follows, and OK takes that result instead of working it out again.

mod held;

use std::sync::Arc;
use std::sync::atomic::Ordering;

use egui::Context;
use photogon_core::filter::Watch;
use photogon_core::{Document, filter};

use crate::app::PhotogonApp;

pub type Op = Arc<dyn Fn(&mut Document) + Send + Sync>;

pub struct Preview {
    id: u64,
    pub tab: u64,
    /// The document as it was before the operation began.
    pub base: Document,
    /// The newest request, and whether its result is the final one.
    pending: Option<(Op, bool)>,
    running: bool,
    /// Counts the requests, so that late results are known for what they are.
    asked: u64,
    /// The request that the whole picture is being worked out for.
    whole: Option<u64>,
    /// Set when that is no longer wanted.
    watch: Watch,
    /// `result` is what OK would give.
    done: bool,
    /// OK was pressed while the final result was still on its way.
    waiting: Option<(&'static str, std::time::Instant)>,
    /// The newest result, for a dialog's own preview.
    pub result: Option<Document>,
    /// How many results have arrived.
    pub count: u64,
    /// The canvas shows the result rather than the picture before.
    pub shown: bool,
}

impl PhotogonApp {
    /// Starts previewing on the current tab. Until it ends, the tab's document
    /// shows the preview rather than committed work.
    pub fn begin_preview(&mut self) -> bool {
        self.cancel_preview();
        self.preview_count += 1;
        let id = self.preview_count;
        let Some(tab) = self.tab_mut() else {
            return false;
        };
        tab.finish_gesture();
        crate::color_picker::typed::teach(&mut tab.doc);
        let (tab, base) = (tab.id, tab.doc.clone());
        self.preview = Some(Preview {
            id,
            tab,
            base,
            pending: None,
            running: false,
            asked: 0,
            whole: None,
            watch: Watch::default(),
            done: false,
            waiting: None,
            result: None,
            count: 0,
            shown: true,
        });
        true
    }

    pub fn update_preview(&mut self, ctx: &Context, op: Op) {
        self.ask_preview(ctx, op, false);
    }

    /// Like `update_preview`, for an operation whose result is final.
    pub fn update_preview_final(&mut self, ctx: &Context, op: Op) {
        self.ask_preview(ctx, op, true);
    }

    fn ask_preview(&mut self, ctx: &Context, op: Op, last: bool) {
        if let Some(preview) = &mut self.preview {
            preview.pending = Some((op, last));
            preview.asked += 1;
            preview.watch.stop.store(true, Ordering::Relaxed);
            preview.done = false;
        }
        self.pump_preview(ctx);
    }

    /// Whether the newest request is on screen and nothing is being worked
    /// out for it.
    pub fn preview_rests(&self) -> bool {
        self.preview
            .as_ref()
            .is_some_and(|p| !p.running && p.pending.is_none() && p.whole != Some(p.asked))
    }

    /// Works out the whole picture for the newest request while its first
    /// part is on screen. `op` must do the same as that request.
    pub fn complete_preview(&mut self, ctx: &Context, op: Op) {
        let Some(preview) = &mut self.preview else {
            return;
        };
        let (id, asked, base) = (preview.id, preview.asked, preview.base.clone());
        preview.whole = Some(asked);
        preview.watch = Watch::default();
        let watch = preview.watch.clone();
        let again = ctx.clone();
        self.jobs.spawn(ctx, "Preview", move || {
            let mut doc = base;
            filter::watched(watch, || op(&mut doc));
            doc.match_depth();
            Box::new(move |app: &mut PhotogonApp| {
                let newest = |p: &&mut Preview| p.id == id && p.asked == asked;
                if let Some(p) = app.preview.as_mut().filter(newest) {
                    p.whole = None;
                    app.take_preview(&again, doc, true);
                }
            })
        });
    }

    fn pump_preview(&mut self, ctx: &Context) {
        let Some(preview) = &mut self.preview else {
            return;
        };
        if preview.running {
            return;
        }
        let Some((op, last)) = preview.pending.take() else {
            return;
        };
        preview.running = true;
        let (id, asked) = (preview.id, preview.asked);
        let base = preview.base.clone();
        let again = ctx.clone();
        self.jobs.spawn(ctx, "Preview", move || {
            let mut doc = base;
            op(&mut doc);
            if last {
                doc.match_depth();
            }
            Box::new(move |app: &mut PhotogonApp| {
                let Some(p) = app.preview.as_mut().filter(|p| p.id == id) else {
                    return;
                };
                p.running = false;
                let last = last && p.asked == asked;
                app.take_preview(&again, doc, last);
                app.pump_preview(&again);
            })
        });
    }

    fn take_preview(&mut self, ctx: &Context, doc: Document, last: bool) {
        let Some(preview) = &mut self.preview else {
            return;
        };
        preview.count += 1;
        preview.result = Some(doc);
        preview.done = last;
        match preview.waiting {
            Some((label, _)) if last => self.keep_result(label),
            _ => self.put_preview(),
        }
        ctx.request_repaint();
    }

    /// Makes the final result one undo step.
    fn keep_result(&mut self, label: &'static str) {
        let Some(preview) = self.preview.take() else {
            return;
        };
        let tab = self.tabs.iter_mut().find(|t| t.id == preview.tab);
        if let (Some(tab), Some(doc)) = (tab, preview.result) {
            tab.doc = doc;
            tab.conclude(label, &preview.base);
        }
    }

    /// Puts the result, or the picture before, on the canvas.
    fn put_preview(&mut self) {
        let Some(preview) = &self.preview else {
            return;
        };
        let doc = preview.result.as_ref().filter(|_| preview.shown);
        let doc = doc.unwrap_or(&preview.base).clone();
        let tab = preview.tab;
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == tab) {
            tab.doc = doc;
        }
    }

    /// Whether the canvas shows the result; the work goes on either way.
    pub fn show_preview_on_canvas(&mut self, shown: bool) {
        if let Some(preview) = &mut self.preview
            && preview.shown != shown
        {
            preview.shown = shown;
            self.put_preview();
        }
    }

    /// Ends the preview and puts the original document back.
    pub fn cancel_preview(&mut self) {
        let ended = self.preview.take();
        if let Some(preview) = &ended {
            preview.watch.stop.store(true, Ordering::Relaxed);
        }
        if let Some(preview) = ended
            && let Some(tab) = self.tabs.iter_mut().find(|t| t.id == preview.tab)
        {
            tab.doc = preview.base;
        }
    }

    /// Ends the preview and applies the real operation as one undo step.
    pub fn commit_preview(
        &mut self,
        ctx: &Context,
        label: &'static str,
        edit: impl FnOnce(&mut Document) -> bool + Send + 'static,
    ) {
        self.cancel_preview();
        self.edit_job(ctx, label, edit);
    }

    /// Like `commit_preview`, for a preview whose final result may already be
    /// there, or on its way.
    pub fn commit_result(
        &mut self,
        ctx: &Context,
        label: &'static str,
        edit: impl FnOnce(&mut Document) -> bool + Send + 'static,
    ) {
        let coming = |p: &Preview| p.whole == Some(p.asked);
        match &mut self.preview {
            Some(p) if p.done => self.keep_result(label),
            Some(p) if coming(p) => p.waiting = Some((label, std::time::Instant::now())),
            _ => self.commit_preview(ctx, label, edit),
        }
    }
}
