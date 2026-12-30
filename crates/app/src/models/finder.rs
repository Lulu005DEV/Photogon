//! The object under the pointer, shown while Object Selection waits for a
//! click. Everything slow happens on threads of its own, so the pointer
//! stays quick and other work can go on.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use egui::Context;
use photogon_ai::click::Seen;
use photogon_ai::{Kit, Map, Model, Result};
use photogon_core::Document;
use photogon_core::composite::dirty_tiles;
use photogon_core::segment::Image;

use super::growing::{Growing, News};
use super::under::{Under, has};
use super::{edge, find};
use crate::app::PhotogonApp;
use crate::tools::Tool;

/// How many objects are remembered.
const KEPT: usize = 12;

/// Which state of which picture was looked at.
pub(super) type Of = (u64, u64);

/// What the model saw, and a copy of the picture to show objects on.
#[derive(Clone)]
pub(super) struct Look {
    pub seen: Arc<Seen>,
    pub small: Arc<Image>,
}

/// A picture the model has looked at.
struct Looked {
    of: Of,
    doc: Document,
    look: Look,
}

#[derive(Default)]
pub(crate) struct Finder {
    looked: Option<Looked>,
    /// The picture that is being looked at.
    at: Option<Document>,
    looking: Option<(Of, Receiver<Result<Look>>)>,
    asking: Option<Growing>,
    /// The point that was asked last.
    asked: Option<(f32, f32)>,
    pub(super) found: Option<Under>,
    /// Whether `found` answers what was asked last. Until then the object from
    /// before stays in view.
    fresh: bool,
    /// Whole objects that were found in this picture, and how large they are.
    known: Vec<(usize, Map)>,
}

impl Finder {
    /// After a step that changed no pixel, such as a selection, what was
    /// seen still holds.
    fn keep_up(&mut self, of: Of, doc: &Document) {
        if let Some(l) = &mut self.looked
            && l.of != of
            && l.of.0 == of.0
            && dirty_tiles(Some(&l.doc), doc).is_empty()
        {
            if let Some(found) = self.found.as_mut().filter(|u| u.of == l.of) {
                found.of = of;
            }
            if let Some(asking) = self.asking.as_mut().filter(|a| a.of == l.of) {
                asking.of = of;
            }
            (l.of, l.doc) = (of, doc.clone());
        }
        if self.found.as_ref().is_some_and(|u| u.of != of) {
            self.found = None;
        }
        if self.looked.as_ref().is_none_or(|l| l.of != of) {
            self.known.clear();
            self.asking = None;
        }
    }

    /// Takes in what came. A thing that is all there is remembered.
    fn listen(&mut self, size: Option<(f32, f32)>) {
        let Some(asking) = &self.asking else {
            return;
        };
        let (map, done) = match asking.news() {
            News::Nothing => return,
            News::Larger(map) => (Some(map), false),
            News::Done(map) => (map, true),
        };
        if let (Some(map), Some(size)) = (map, size) {
            self.fresh = true;
            self.found = Some(Under::new(asking.of, map, size));
        }
        if done {
            self.asking = None;
            if !self.fresh {
                // There is nothing under the pointer.
                self.found = None;
                return;
            }
            if self.known.len() >= KEPT {
                self.known.remove(0);
            }
            let whole = self.found.as_ref().map(|u| u.map.clone());
            let size = |m: &Map| m.data.iter().filter(|v| **v > 0.5).count();
            self.known.extend(whole.map(|m| (size(&m), m)));
        }
    }

    /// The smallest object that is known already at a point.
    fn known_at(&self, of: Of, at: (f32, f32), size: (f32, f32)) -> Option<Under> {
        let there = |m: &&(usize, Map)| has(&m.1, size, at);
        let map = self.known.iter().filter(there).min_by_key(|m| m.0)?;
        Some(Under::new(of, map.1.clone(), size))
    }
}

/// Runs `work` on a thread and wakes the window when it is done.
fn apart<T: Send + 'static>(
    ctx: &Context,
    work: impl FnOnce() -> T + Send + 'static,
) -> Receiver<T> {
    let (sender, receiver) = channel();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        // Nobody listens once the program is closed.
        let _ = sender.send(work());
        ctx.request_repaint();
    });
    receiver
}

/// What a thread sent, and whether it is still at work.
fn taken<T>(slot: &mut Option<(Of, Receiver<Result<T>>)>) -> Option<(Of, T)> {
    let (of, receiver) = slot.as_ref()?;
    match receiver.try_recv() {
        Err(TryRecvError::Empty) => None,
        answer => {
            let of = *of;
            *slot = None;
            answer.ok()?.ok().map(|v| (of, v))
        }
    }
}

impl PhotogonApp {
    /// The model, when Object Selection is waiting for a click.
    fn finder_kit(&self) -> Option<Arc<Kit>> {
        let on = self.tools.current == Tool::ObjectSelect && self.tools.options.pick.finder;
        let free = self.dialog.is_none() && !self.is_in_a_window() && self.transform.is_none();
        (on && free).then(|| self.model(Model::Object)).flatten()
    }

    pub(super) fn poll_finder(&mut self) {
        let f = &mut self.models.finder;
        if let Some((of, look)) = taken(&mut f.looking) {
            f.asked = None;
            f.looked = f.at.take().map(|doc| Looked { of, doc, look });
        }
        let of = f.asking.as_ref().map(|a| a.of.0);
        let tab = self.tabs.iter().find(|t| Some(t.id) == of);
        let size = tab.map(|t| (t.doc.width as f32, t.doc.height as f32));
        f.listen(size);
    }

    /// Looks at the picture, and asks what is under the pointer.
    pub(crate) fn run_finder(&mut self, ctx: &Context, pointer: Option<(f32, f32)>) {
        let Some(kit) = self.finder_kit() else {
            let f = &mut self.models.finder;
            (f.found, f.asking) = (None, None);
            return;
        };
        let Some(tab) = self.tab() else {
            return;
        };
        let of = (tab.id, tab.history.state());
        let doc = tab.doc.clone();
        let f = &mut self.models.finder;
        f.keep_up(of, &doc);
        let Some(looked) = f.looked.as_ref().filter(|l| l.of == of) else {
            if f.looking.is_none() && !self.jobs.is_busy() {
                f.at = Some(doc.clone());
                let look = move || {
                    let image = Image::from_doc(&doc, doc.canvas());
                    let small = Arc::new(image.reduced(edge::SIDE).0);
                    let seen = Arc::new(kit.click()?.look(&find::picture(&image))?);
                    Ok(Look { seen, small })
                };
                self.models.finder.looking = Some((of, apart(ctx, look)));
            }
            return;
        };
        let Some(at) = pointer else {
            (f.found, f.asking) = (None, None);
            return;
        };
        let near = |p: (f32, f32)| (p.0 - at.0).abs() + (p.1 - at.1).abs() < 3.0;
        let shown = f.found.as_ref().is_some_and(|u| u.has(at));
        if self.tools.pressed || shown || f.asked.is_some_and(near) {
            return;
        }
        let size = (doc.width as f32, doc.height as f32);
        if let Some(known) = f.known_at(of, at, size) {
            (f.found, f.asking, f.asked) = (Some(known), None, Some(at));
            return;
        }
        // The pointer went somewhere else: what was asked is given up.
        (f.asked, f.fresh) = (Some(at), false);
        let look = looked.look.clone();
        f.asking = Some(Growing::ask(ctx, kit, look, of, (at, size)));
    }

    /// The object that is shown under the pointer, and the box around it.
    pub(crate) fn object_at(&self, at: (f32, f32)) -> Option<([f32; 4], Map)> {
        let found = self.models.finder.found.as_ref()?;
        let on = found.has(at).then(|| found.bounds()).flatten();
        on.map(|area| (area, found.map.clone()))
    }

    /// Puts the veil away once the object is chosen. It comes back with the
    /// next object the pointer reaches.
    pub(crate) fn take_object(&mut self, at: (f32, f32)) {
        let f = &mut self.models.finder;
        (f.found, f.asking, f.asked) = (None, None, Some(at));
    }

    /// Whether an answer is still on its way.
    pub(crate) fn is_looking_for_objects(&self) -> bool {
        let f = &self.models.finder;
        f.looking.is_some() || f.asking.is_some()
    }

    /// Whether the picture was looked at and nothing is under the pointer.
    pub(crate) fn found_no_object(&self) -> bool {
        self.models.finder.asked.is_some() && !self.is_looking_for_objects()
    }
}
