//! Fonts and text rendering.

mod along;
mod bars;
mod bend;
mod compose;
mod convert;
mod cursor;
mod embolden;
mod emoji;
mod face_list;
mod faces;
mod fitting;
mod glyphs;
mod hyphen;
mod layout;
mod lines;
pub mod names;
mod optical;
mod outline;
mod path;
mod place;
mod sample;
pub mod search;
mod setting;
mod settle;
mod shaping;
pub mod spell;
mod style;
mod vertical;
mod warp;

pub use along::{Along, TextLine};

pub use bend::Bend;
pub use convert::{to_selection, to_shapes, to_work_path};
pub use cursor::Area;
pub use glyphs::{BLOCKS, Block};
pub use layout::{Bar, Glyph, Layout, Line};
pub use outline::{Part, to_skia_path};
pub use sample::Sample;

use cosmic_text::{FontSystem, SwashCache, fontdb};
use kurbo::Affine;

use crate::color::Rgba8;
use crate::doc::TextSpec;
use crate::tile::Plane;
use crate::vector::paint_all;

use faces::FaceName;

/// The fonts available to text layers. Creating one scans the system fonts,
/// which can take a while, so do it off the UI thread.
pub struct FontLibrary {
    system: FontSystem,
    cache: SwashCache,
    /// Family used when a spec names none or names a missing one.
    fallback: Option<String>,
    faces: Vec<FaceName>,
    profiles: optical::Profiles,
}

impl FontLibrary {
    /// System fonts plus the given font files, the first of which becomes the
    /// fallback so that text always renders.
    pub fn new(bundled: Vec<Vec<u8>>) -> Self {
        let mut db = fontdb::Database::new();
        let mut fallback = None;
        for data in bundled {
            let before = db.len();
            db.load_font_data(data);
            if fallback.is_none() && db.len() > before {
                fallback = db
                    .faces()
                    .last()
                    .and_then(|f| f.families.first())
                    .map(|f| f.0.clone());
            }
        }
        db.load_system_fonts();
        let faces = face_list::list(&db);
        names::publish(faces.clone(), fallback.as_deref());
        Self {
            system: FontSystem::new_with_locale_and_db("en-US".into(), db),
            cache: SwashCache::new(),
            fallback,
            faces,
            profiles: optical::Profiles::default(),
        }
    }

    /// No fonts at all, for pictures that hold no text.
    pub fn empty() -> Self {
        Self {
            system: FontSystem::new_with_locale_and_db("en-US".into(), fontdb::Database::new()),
            cache: SwashCache::new(),
            fallback: None,
            faces: Vec::new(),
            profiles: optical::Profiles::default(),
        }
    }

    /// The family used when none is named.
    pub fn standard(&self) -> &str {
        self.fallback.as_deref().unwrap_or_default()
    }

    /// Installed family names, sorted.
    pub fn families(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .system
            .db()
            .faces()
            .filter_map(|f| f.families.first().map(|n| n.0.clone()))
            .collect();
        names.sort();
        names.dedup();
        names
    }

    pub fn has_family(&self, name: &str) -> bool {
        self.system
            .db()
            .faces()
            .any(|f| f.families.iter().any(|n| n.0 == name))
    }

    /// The outlines of the text in layer coordinates, one path per colour.
    pub fn parts(&mut self, spec: &TextSpec) -> Vec<Part> {
        let layout = self.layout(spec);
        self.parts_of(spec, &layout, &[])
    }

    /// As `parts`, leaving out the glyphs in `skip` (sorted).
    fn parts_of(&mut self, spec: &TextSpec, layout: &Layout, skip: &[usize]) -> Vec<Part> {
        let along = Along::of(spec, layout);
        let cache = &mut self.cache;
        let mut parts = outline::parts(&mut self.system, cache, layout, along.as_ref(), skip);
        if let Some(warp) = spec.warp.filter(|_| along.is_none()) {
            warp::apply(&mut parts, &warp, layout);
        }
        let map = Affine::new(spec.transform);
        parts.iter_mut().for_each(|p| p.path.apply_affine(map));
        parts
    }

    /// Pixels for a text spec, in layer coordinates.
    pub fn render(&mut self, spec: &TextSpec) -> Plane<Rgba8> {
        let mut layout = self.layout(spec);
        settle::on_pixels(&mut layout, spec);
        let chars: Vec<char> = spec.text.chars().collect();
        let pictures = emoji::pictures(&mut self.system, &mut self.cache, &layout, &chars);
        let skip: Vec<usize> = pictures.iter().map(|p| p.glyph).collect();
        let paths: Vec<_> = self
            .parts_of(spec, &layout, &skip)
            .iter()
            .filter_map(|p| Some((to_skia_path(&p.path)?, p.color)))
            .collect();
        let mut plane = paint_all(&paths, spec.anti_alias);
        let [.., e, f] = spec.transform;
        emoji::draw(&mut plane, &pictures, (e.round() as i32, f.round() as i32));
        plane
    }
}
