//! Pixels on the way from one picture to another.

use crate::cms::working;
use crate::depth::Px;
use crate::doc::{Document, Layer};
use crate::geom::IRect;
use crate::mode::ColorMode;
use crate::tile::{InkPx, Pixels, Sheet};

/// Pixels lifted from a layer, placed in canvas coordinates.
#[derive(Clone)]
pub struct Clip {
    pub rect: IRect,
    /// How they look, in sRGB or the picture's own RGB.
    pub data: Vec<Px>,
    /// Their own values, when they come from a picture that is not plain sRGB,
    /// with a document that says what those mean.
    own: Option<Box<(Document, Vec<InkPx>)>>,
}

impl Clip {
    pub fn new(rect: IRect, data: Vec<Px>) -> Self {
        Self {
            rect,
            data,
            own: None,
        }
    }

    /// Pixels with values of `doc`.
    pub(super) fn of(doc: &Document, rect: IRect, px: Vec<InkPx>) -> Self {
        if doc.is_rgb() && doc.info.icc.is_none() {
            let data = px.into_iter().map(|p| Sheet::Colors.view(p)).collect();
            return Self::new(rect, data);
        }
        Self {
            rect,
            data: doc.own().shown_inks(&px),
            own: Some(Box::new((doc.meaning(), px))),
        }
    }

    /// Whether it comes from a picture of the same kind of color as `doc` with
    /// another profile, so that its numbers mean something else there.
    pub fn differs(&self, doc: &Document) -> bool {
        let Some(own) = &self.own else {
            return doc.is_rgb() && !doc.profile().is_srgb();
        };
        let kind = |d: &Document| (d.is_rgb(), d.info.mode == ColorMode::Cmyk);
        let profile = |d: &Document| match d.info.mode {
            ColorMode::Cmyk => d.press_profile(),
            _ => Some(d.profile()),
        };
        let same = match (profile(&own.0), profile(doc)) {
            (Some(a), Some(b)) => a.same(&b),
            (a, b) => a.is_none() && b.is_none(),
        };
        kind(&own.0) == kind(doc) && kind(doc) != (false, false) && !same
    }

    /// The clip for `doc`, which has another profile: with the same numbers, or
    /// with others that look the same.
    pub fn for_profile_of(&self, doc: &Document, numbers: bool) -> Self {
        let own = self.own.as_ref().map(|o| (o.0.clone(), o.1.clone()));
        let (mut of, px) = own.unwrap_or_else(|| {
            let whole = |p: &Px| [p[0], p[1], p[2], p[3], 1.0];
            (Document::empty(1, 1), self.data.iter().map(whole).collect())
        });
        if numbers {
            of.info.icc = doc.info.icc.clone();
            return Self::of(&of, self.rect, px);
        }
        let target = match doc.info.mode {
            ColorMode::Cmyk => doc.press_profile(),
            _ => Some(doc.profile()),
        };
        let mut layer = Layer::raster(of.allocate_id(), "Clip");
        layer.pixels = Pixels::new(of.store());
        layer.pixels.write_inks(self.rect, &px);
        let id = of.insert_top(layer);
        let done = target.is_some_and(|t| of.convert_profile(&t, working().intent).is_ok());
        match of.layer(id).filter(|_| done) {
            Some(layer) => {
                let px = layer.read_whole(self.rect);
                Self::of(&of, self.rect, px)
            }
            None => self.clone(),
        }
    }

    /// The same somewhere else.
    pub(super) fn at(&self, rect: IRect) -> Self {
        Self {
            rect,
            ..self.clone()
        }
    }

    /// The pixels as `doc` stores its own.
    pub(super) fn stored(&self, doc: &Document) -> Pixels {
        if let Some(own) = &self.own
            && doc.speaks_like(&own.0)
        {
            let mut out = Pixels::new(doc.store());
            out.write_inks(self.rect, &own.1);
            return out;
        }
        doc.adopt(Pixels::from_rect(doc.depth, self.rect, &self.data))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::cms::Profile;
    use crate::select::pixels::{copy, paste};

    #[test]
    fn colors_or_numbers_go_into_a_picture_with_another_profile() {
        let from = Document::new(6, 6, Some([200, 60, 40, 255]));
        let clip = copy(&from).unwrap();
        let mut to = Document::new(6, 6, None);
        assert!(!clip.differs(&to));
        to.assign_profile(Some(&Profile::display_p3())).unwrap();
        assert!(clip.differs(&to));
        let mut same = to.clone();
        let id = paste(&mut same, &clip.for_profile_of(&to, true), "A");
        assert_eq!(same.layer(id).unwrap().pixel8(2, 2), [200, 60, 40, 255]);
        let look = clip.for_profile_of(&to, false);
        assert!(!look.differs(&to));
        let id = paste(&mut to, &look, "B");
        // sRGB (200, 60, 40) in Display P3.
        let [r, g, b, _] = to.layer(id).unwrap().pixel8(2, 2);
        assert!(r.abs_diff(186) <= 2 && g.abs_diff(71) <= 2 && b.abs_diff(51) <= 3);
        let back = copy(&to).unwrap();
        assert!(back.differs(&from));
        let mut home = from.clone();
        let id = paste(&mut home, &back.for_profile_of(&from, false), "C");
        let home = home.layer(id).unwrap().pixel8(2, 2);
        assert!(
            home[0].abs_diff(200) <= 1 && home[1].abs_diff(60) <= 1,
            "{home:?}"
        );
    }
}
