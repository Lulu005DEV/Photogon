//! Patterns for the library: draw a small tile, then add it.

use photogon_core::Document;
use photogon_core::color::WHITE;
use photogon_core::composite::render_display;
use photogon_core::fill::{MAX_PATTERN, Pattern};
use photogon_core::select;

use crate::app::PhotogonApp;
use crate::patterns::PatternChoice;
use crate::tools::Tool;

impl PhotogonApp {
    /// Opens a small blank tile, zoomed in, ready to draw a pattern on.
    pub(super) fn new_pattern_tile(&mut self) {
        self.new_untitled(Document::new(32, 32, Some(WHITE)));
        if let Some(tab) = self.tab_mut() {
            tab.view.fit_pending = false;
            tab.view.zoom = 16.0;
        }
        self.tools.select(Tool::Pencil);
        self.status = "Draw the tile, then choose Edit > Add Pattern to Library.".to_owned();
    }

    /// Adds the picture in the selection (or the whole canvas) to the pattern
    /// library, where every document can use it.
    pub(super) fn add_pattern_to_library(&mut self) {
        let Some(tab) = self.tab() else {
            return;
        };
        let canvas = tab.doc.canvas();
        let rect = select::bounds(&tab.doc).map_or(canvas, |b| b.intersect(canvas));
        let (w, h) = (rect.w.max(0) as u32, rect.h.max(0) as u32);
        if w == 0 || h == 0 || w > MAX_PATTERN || h > MAX_PATTERN {
            self.status = format!(
                "A pattern can be at most {MAX_PATTERN} by {MAX_PATTERN} pixels; select a smaller area."
            );
            return;
        }
        let pixels = render_display(&tab.doc, rect);
        let typed = self.patterns.name.trim().to_owned();
        let name = if typed.is_empty() {
            self.patterns.free_name("Pattern")
        } else {
            typed
        };
        let Some(tile) = Pattern::new(0, &name, w, h, pixels) else {
            return;
        };
        let note = self.patterns.add(tile);
        self.tools.options.pattern = PatternChoice::Saved(name.clone());
        self.patterns.name.clear();
        self.status = note.unwrap_or_else(|| format!("{name} added to the pattern library."));
    }
}
