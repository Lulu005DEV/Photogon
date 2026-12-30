//! Opening the windows of the large filters.

use super::*;
use super::{Easel, Stage};
use crate::app::PhotogonApp;
use look::Look;
use photogon_core::LayerKind;
use photogon_core::doc::SmartWork;
use photogon_core::filter::fx::FxKind;
use photogon_core::filter::window::{Blurs, Large, LensBlur, Lights};
use photogon_core::paint::can_paint;

/// Whether this filter has a window here.
pub fn has(kind: FxKind) -> bool {
    use FxKind as K;
    matches!(
        kind,
        K::FieldBlur
            | K::IrisBlur
            | K::TiltShiftBlur
            | K::PathBlur
            | K::SpinBlur
            | K::LensBlur
            | K::LightingEffects
    )
}

/// Opens the window for a filter on the active layer.
pub fn begin(app: &mut PhotogonApp, kind: FxKind) {
    let large = match kind {
        FxKind::LensBlur => Large::LensBlur(LensBlur::default()),
        FxKind::LightingEffects => Large::Lighting(Lights::default()),
        _ => Large::BlurGallery(Blurs::default()),
    };
    let Some(w) = open(app, large, None) else {
        return;
    };
    let size = (w.doc.width as f32, w.doc.height as f32);
    match &mut w.large {
        Large::BlurGallery(b) => {
            w.blur.kind = Kind::of(kind);
            w.blur.pick = Some(blur_pins::first(b, w.blur.kind, size));
        }
        Large::Lighting(l) => {
            l.lights.push(light_pins::first(size));
            w.light.pick = 0;
        }
        _ => {}
    }
}

/// Opens it with the settings of a smart filter that is there.
pub fn edit(app: &mut PhotogonApp, i: usize) {
    let work = app.tab().and_then(|t| {
        let LayerKind::Smart(spec) = &t.doc.active_layer()?.props.kind else {
            return None;
        };
        match &spec.filters.get(i)?.work {
            SmartWork::Large(work) => Some((**work).clone()),
            _ => None,
        }
    });
    if let Some(work) = work
        && let Some(w) = open(app, work, Some(i))
    {
        w.source = Source::kept(&w.large);
    }
}

fn open(app: &mut PhotogonApp, large: Large, edits: Option<usize>) -> Option<&mut Work> {
    app.end_sessions();
    let tab = app.tabs.get_mut(app.current)?;
    tab.finish_gesture();
    let (doc, id, colors) = (tab.doc.clone(), tab.id, tab.colors());
    let layer = doc.active?;
    if edits.is_none() && !doc.is_smart(layer) && !can_paint(&doc, layer) {
        app.cannot_paint(large.name());
        return None;
    }
    app.stage = Some(Stage::Large(Box::new(Work {
        tab: id,
        layer,
        edits,
        easel: Easel::default(),
        look: Look::new(doc.clone(), colors),
        doc,
        large,
        past: Vec::new(),
        ahead: Vec::new(),
        blur: blur_pins::State::default(),
        light: light_pins::State::default(),
        source: Source::default(),
    })));
    match &mut app.stage {
        Some(Stage::Large(w)) => Some(w),
        _ => None,
    }
}
