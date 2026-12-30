//! The colors of a picture on the screen. The canvas works them out tile by
//! tile; every preview in a panel or window goes through here, so that it
//! shows the same.

use std::sync::{Arc, Mutex, PoisonError};

use egui::Color32;
use photogon_core::Document;
use photogon_core::cms::{ViewSettings, ViewTransform, default_proof};
use photogon_core::depth::Px;
use photogon_core::mode::ColorMode;

/// Turns a picture's numbers, as they look (see `render_look`), into the ones
/// for the screen.
#[derive(Clone, Default)]
pub struct Colors(Option<Arc<ViewTransform>>);

type Key = (ColorMode, Option<Arc<Vec<u8>>>, ViewSettings);

/// The last few, because making one takes a moment.
static MADE: Mutex<Vec<(Key, Colors)>> = Mutex::new(Vec::new());

fn same(a: &Key, b: &Key) -> bool {
    let icc = match (&a.1, &b.1) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    };
    icc && a.0 == b.0 && a.2 == b.2
}

impl Colors {
    /// As the canvas shows `doc` with `view`: its profile, a soft proof and
    /// the exposure of the view.
    pub fn of(doc: &Document, view: &ViewSettings) -> Self {
        let view = ViewSettings {
            plate: None,
            aids: Default::default(),
            ..view.clone()
        };
        let key = (doc.info.mode.clone(), doc.info.icc.clone(), view);
        let mut made = MADE.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, colors)) = made.iter().find(|m| same(&m.0, &key)) {
            return colors.clone();
        }
        // The canvas says so when a profile cannot be used.
        let transform = ViewTransform::build(&doc.profile(), &key.2);
        let colors = Self(transform.ok().flatten().map(Arc::new));
        made.truncate(3);
        made.insert(0, (key, colors.clone()));
        colors
    }

    /// With nothing but the picture's profile, for small pictures of it.
    pub fn plain(doc: &Document) -> Self {
        Self::of(doc, &ViewSettings::new(default_proof()))
    }

    /// Tells one way of showing from another.
    pub fn mark(&self) -> usize {
        self.0.as_ref().map_or(0, |t| Arc::as_ptr(t) as usize)
    }

    pub fn apply(&self, px: &mut [Px]) {
        if let Some(t) = &self.0 {
            t.apply(px);
        }
    }

    /// Pixels ready for a texture.
    pub fn pixels(&self, mut px: Vec<Px>) -> Vec<Color32> {
        self.apply(&mut px);
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        let one = |p: &Px| {
            let [r, g, b, a] = p.map(byte);
            Color32::from_rgba_unmultiplied(r, g, b, a)
        };
        px.iter().map(one).collect()
    }

    /// The same for pictures that were made with 8 bits.
    pub fn bytes(&self, px: &mut [[u8; 4]]) {
        if self.0.is_none() {
            return;
        }
        let mut whole: Vec<Px> = px
            .iter()
            .map(|p| photogon_core::color::to_f32(*p))
            .collect();
        self.apply(&mut whole);
        for (p, new) in px.iter_mut().zip(whole) {
            *p = new.map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
        }
    }
}

impl crate::session::Tab {
    /// What turns this picture's numbers into the canvas's colors.
    pub fn colors(&self) -> Colors {
        Colors::of(&self.doc, &self.proof)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use photogon_core::cms::{Profile, default_proof};

    fn shown(doc: &Document, view: &ViewSettings) -> Px {
        let mut px = [[0.6, 0.4, 0.3, 1.0]];
        Colors::of(doc, view).apply(&mut px);
        px[0]
    }

    #[test]
    #[allow(clippy::unwrap_used)]
    fn previews_follow_the_profile_and_the_exposure() {
        let mut view = ViewSettings::new(default_proof());
        let mut doc = Document::new(4, 4, None);
        assert_eq!(shown(&doc, &view), [0.6, 0.4, 0.3, 1.0]);
        doc.assign_profile(Some(&Profile::display_p3())).unwrap();
        let wide = shown(&doc, &view);
        assert!(wide[0] > 0.61, "a wide profile's red is stronger: {wide:?}");
        view.exposure = -1.0;
        assert!(shown(&doc, &view)[1] < wide[1] - 0.05);
    }
}
