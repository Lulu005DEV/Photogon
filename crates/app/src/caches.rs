//! Keeping the tile caches of every picture on view up to date, and sending
//! finished renders to the cache that asked for them.

use std::time::{Duration, Instant};

use egui::Context;

use crate::app::PhotogonApp;
use crate::canvas::renderer::Rendered;

impl PhotogonApp {
    /// The cache a finished render belongs to: Quick Compare's, a second
    /// pane's, an extra window's, or a tab's.
    pub(crate) fn cache_for_render_id(
        &mut self,
        id: u64,
    ) -> Option<&mut crate::canvas::cache::Cache> {
        use crate::workspace::windows::{MIRROR_BIT, VIEW_BASE};
        if id & crate::canvas::compare::BIT != 0 {
            return self
                .workspace
                .compare
                .as_mut()
                .filter(|c| c.renderer_id() == id)
                .map(|c| &mut c.cache);
        }
        if id & MIRROR_BIT != 0 {
            let tab = id & !MIRROR_BIT;
            return self
                .workspace
                .windows
                .split
                .as_mut()
                .filter(|_| self.tabs.get(self.current).is_some_and(|t| t.id == tab))
                .map(|s| &mut s.cache);
        }
        if id & VIEW_BASE != 0 {
            return self
                .workspace
                .windows
                .views
                .iter_mut()
                .find(|v| v.render_id() == id)
                .map(|v| &mut v.cache);
        }
        self.tabs
            .iter_mut()
            .find(|t| t.id == id)
            .map(|t| &mut t.cache)
    }

    /// Draws every picture and its thumbnails again, after something changed
    /// that is no part of them.
    pub(crate) fn draw_all_again(&mut self) {
        self.thumbnails = Default::default();
        let windows = &mut self.workspace.windows;
        let tabs = self.tabs.iter_mut().map(|t| &mut t.cache);
        let split = windows.split.iter_mut().map(|s| &mut s.cache);
        let views = windows.views.iter_mut().map(|v| &mut v.cache);
        let compare = self.workspace.compare.iter_mut().map(|c| &mut c.cache);
        for cache in tabs.chain(split).chain(views).chain(compare) {
            cache.forget();
        }
    }

    pub(crate) fn take_tiles(&mut self, ctx: &Context, mut done: Rendered) {
        if let Some(warning) = done.warning.take() {
            self.status = warning;
        }
        if let Some(cache) = self.cache_for_render_id(done.tab) {
            cache.accept(ctx, done);
        }
    }

    /// While a stroke is painted, draws what the last move did before the
    /// frame goes to the screen, as long as that takes no more than a moment.
    /// Otherwise it would be seen a frame later.
    pub(crate) fn keep_up(&mut self, ctx: &Context) {
        const MOMENT: Duration = Duration::from_millis(10);
        let t = &self.tools;
        let paints = t.stroke.is_some() || t.mixer.is_some() || t.smear.is_some();
        if !paints {
            return;
        }
        let until = Instant::now() + MOMENT;
        // Tiles asked for before the move come first; after them its own.
        let rounds = 1 + usize::from(self.renderer.is_busy());
        for _ in 0..rounds {
            self.sync_caches();
            if !self.renderer.is_busy() {
                return;
            }
            let left = until.saturating_duration_since(Instant::now());
            let Some(done) = self.renderer.wait(left) else {
                return;
            };
            self.take_tiles(ctx, done);
        }
    }

    /// Asks for new tiles for every picture that is on view: the front tab,
    /// tabs in their own windows or in the second pane, Quick Compare's
    /// "before", and the extra windows.
    pub(crate) fn sync_caches(&mut self) {
        use crate::workspace::windows::{Other, Split};
        let front = self.tabs.get(self.current).map(|t| t.id);
        let other = match self.workspace.windows.split.as_ref().map(|s| s.other) {
            Some(Other::Tab(id)) => Some(id),
            _ => None,
        };
        for tab in &mut self.tabs {
            if Some(tab.id) == front || tab.detached || Some(tab.id) == other {
                let before = self.layer_panel.adjusting.view_previous(tab);
                let doc = before.as_ref().unwrap_or(&tab.doc);
                let look = tab.view.look();
                tab.cache
                    .sync(tab.id, doc, &tab.proof, look, &mut self.renderer);
            }
        }
        let Some(tab) = self.tabs.get(self.current) else {
            self.workspace.compare = None;
            return;
        };
        // Quick Compare belongs to one picture; moving to another ends it.
        match self.workspace.compare.as_mut() {
            Some(c) if c.tab == tab.id => {
                let look = tab.view.look();
                let id = c.renderer_id();
                c.cache
                    .sync(id, &tab.opened, &tab.proof, look, &mut self.renderer);
            }
            Some(_) => self.workspace.compare = None,
            None => {}
        }
        if let Some(split) = self.workspace.windows.split.as_mut()
            && split.other == Other::Mirror
        {
            split.cache.sync(
                Split::mirror_id(tab.id),
                &tab.doc,
                &tab.proof,
                split.view.look(),
                &mut self.renderer,
            );
        }
        for w in &mut self.workspace.windows.views {
            if let Some(t) = self.tabs.iter().find(|t| t.id == w.tab) {
                let (id, look) = (w.render_id(), w.view.look());
                w.cache.sync(id, &t.doc, &t.proof, look, &mut self.renderer);
            }
        }
    }
}
