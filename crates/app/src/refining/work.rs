//! Working out the preview away from the window's own thread.

use std::sync::Arc;

use egui::Context;
use photogon_core::Document;
use photogon_core::segment::fit;

use crate::app::PhotogonApp;

/// Every pixel of a canvas-wide mask at the preview's size, the strongest of
/// those it stands for.
pub(super) fn reduced(mask: &[u8], w: usize, h: usize, factor: usize) -> Vec<u8> {
    if factor == 1 {
        return mask.to_vec();
    }
    let (sw, sh) = (w.div_ceil(factor), h.div_ceil(factor));
    let mut out = vec![0u8; sw * sh];
    for y in 0..h {
        for x in 0..w {
            let to = &mut out[(y / factor) * sw + x / factor];
            *to = (*to).max(mask[y * w + x]);
        }
    }
    out
}

/// Works out the preview again when something changed, one run at a time.
pub(super) fn pump(app: &mut PhotogonApp, ctx: &Context) {
    let Some(s) = app.refining.as_mut() else {
        return;
    };
    if let Some(id) = s.alone.take() {
        // The other layers are out of the way while the edge is worked on.
        let op = move |doc: &mut Document| {
            doc.show_only(id);
        };
        app.update_preview(ctx, Arc::new(op));
        return ctx.request_repaint();
    }
    if !s.stale || s.running {
        return;
    }
    (s.stale, s.running) = (false, true);
    let (tab, w, h, factor) = (s.tab, s.w, s.h, s.factor);
    let (small, now, settings) = (s.small.clone(), s.now.clone(), s.prefs.fit(factor));
    app.jobs.spawn(ctx, "Select and Mask", move || {
        let base = reduced(&now.base, w, h, factor);
        let brushed = reduced(&now.brushed, w, h, factor);
        let fitted = fit(&small, &base, &brushed, settings);
        Box::new(move |app: &mut PhotogonApp| {
            if let Some(s) = app.refining.as_mut().filter(|s| s.tab == tab) {
                s.fitted = Some(fitted);
                s.running = false;
                s.redraw = true;
            }
        })
    });
}
