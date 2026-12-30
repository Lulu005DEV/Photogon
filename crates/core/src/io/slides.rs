//! PDF Presentation: a PDF with a page for each picture, which can show
//! itself page after page.

use std::path::PathBuf;

use kurbo::PathEl;
use pdf_writer::types::{PageMode, TransitionStyle};
use pdf_writer::{Content, Name, Pdf, Rect, TextStr};
use serde::{Deserialize, Serialize};

use super::embed::{Embed, Made};
use super::{IoError, Options, pdf_out};
use crate::doc::{TextAlign, TextSpec};
use crate::text::FontLibrary;

/// How one page gives way to the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Change {
    #[default]
    None,
    Blinds,
    Box,
    Dissolve,
    Fade,
    Glitter,
    Push,
    Split,
    Wipe,
    /// A different one each time.
    Random,
}

impl Change {
    pub const ALL: [(Self, &'static str); 10] = [
        (Self::None, "None"),
        (Self::Blinds, "Blinds"),
        (Self::Box, "Box"),
        (Self::Dissolve, "Dissolve"),
        (Self::Fade, "Fade"),
        (Self::Glitter, "Glitter"),
        (Self::Push, "Push"),
        (Self::Split, "Split"),
        (Self::Wipe, "Wipe"),
        (Self::Random, "Random Transition"),
    ];

    fn style(self, page: usize) -> Option<TransitionStyle> {
        Some(match self {
            Self::None => return None,
            Self::Blinds => TransitionStyle::Blinds,
            Self::Box => TransitionStyle::Box,
            Self::Dissolve => TransitionStyle::Dissolve,
            Self::Fade => TransitionStyle::Fade,
            Self::Glitter => TransitionStyle::Glitter,
            Self::Push => TransitionStyle::Push,
            Self::Split => TransitionStyle::Split,
            Self::Wipe => TransitionStyle::Wipe,
            Self::Random => return Self::ALL[1 + page * 5 % 8].0.style(page),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Slides {
    /// The color behind the pictures.
    pub back: [u8; 3],
    /// Under each picture: its file name, title, author and copyright.
    pub name: bool,
    pub ending: bool,
    pub title: bool,
    pub author: bool,
    pub copyright: bool,
    /// The size of those words, in points.
    pub size: f32,
    /// It opens over the whole screen.
    pub show: bool,
    /// Goes on by itself after this many seconds.
    pub every: Option<f32>,
    pub change: Change,
}

impl Default for Slides {
    fn default() -> Self {
        Self {
            back: [255; 3],
            name: false,
            ending: false,
            title: false,
            author: false,
            copyright: false,
            size: 12.0,
            show: false,
            every: Some(5.0),
            change: Change::None,
        }
    }
}

/// The outlines of a line of words, in the content of a page.
fn words(content: &mut Content, text: &str, at: (f32, f32), size: f32, fonts: &mut FontLibrary) {
    let spec = TextSpec {
        text: text.to_owned(),
        // Large, so that nothing of the shapes is lost.
        size: 100.0,
        align: TextAlign::Center,
        ..TextSpec::default()
    };
    let by = f64::from(size) / 100.0;
    let x = |v: f64| (f64::from(at.0) + v * by) as f32;
    // A page counts from the bottom.
    let y = |v: f64| (f64::from(at.1) - v * by) as f32;
    for part in fonts.parts(&spec) {
        let mut last = kurbo::Point::ZERO;
        for el in part.path.elements() {
            match *el {
                PathEl::MoveTo(p) => {
                    content.move_to(x(p.x), y(p.y));
                    last = p;
                }
                PathEl::LineTo(p) => {
                    content.line_to(x(p.x), y(p.y));
                    last = p;
                }
                PathEl::QuadTo(c, p) => {
                    let (a, b) = (last.lerp(c, 2.0 / 3.0), p.lerp(c, 2.0 / 3.0));
                    content.cubic_to(x(a.x), y(a.y), x(b.x), y(b.y), x(p.x), y(p.y));
                    last = p;
                }
                PathEl::CurveTo(a, b, p) => {
                    content.cubic_to(x(a.x), y(a.y), x(b.x), y(b.y), x(p.x), y(p.y));
                    last = p;
                }
                PathEl::ClosePath => {
                    content.close_path();
                }
            }
        }
        content.fill_nonzero();
    }
}

/// The PDF, and what could not be read. An error when nothing could.
pub fn presentation(
    files: &[PathBuf],
    how: &Slides,
    fonts: &mut FontLibrary,
) -> Result<(Vec<u8>, Vec<String>), IoError> {
    let mut refs = pdf_out::Refs::starting_at(1);
    let (catalog, pages, info) = (refs.next(), refs.next(), refs.next());
    let mut pdf = Pdf::new();
    let (mut kids, mut notes) = (Vec::new(), Vec::new());
    for path in files {
        let file = path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let doc = match super::open(path) {
            Ok(loaded) => loaded.doc,
            Err(e) => {
                notes.push(format!("{file}: {e}"));
                continue;
            }
        };
        let (page, contents) = (refs.next(), refs.next());
        let options = Options::default();
        let mut kept = Made::default();
        let embed = Embed::of(&doc, &options, &mut kept);
        let made = pdf_out::picture(&mut pdf, &mut refs, &doc, &embed, false)?;

        let by = 72.0 / doc.info.dpi.max(1.0);
        let (w, h) = (doc.width as f32 * by, doc.height as f32 * by);
        let fields = super::meta::facts::Facts::read(&doc.info.meta);
        let mut lines = Vec::new();
        if how.name {
            let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned());
            lines.push(if how.ending {
                file
            } else {
                stem.unwrap_or(file)
            });
        }
        for (on, text) in [
            (how.title, &fields.title),
            (how.author, &fields.author),
            (how.copyright, &fields.copyright),
        ] {
            if on && !text.is_empty() {
                lines.push(text.clone());
            }
        }
        let line = how.size * 1.4;
        let below = if lines.is_empty() {
            0.0
        } else {
            line * (lines.len() as f32 + 0.6)
        };
        let [r, g, b] = how.back.map(|v| f32::from(v) / 255.0);
        let mut content = Content::new();
        content.set_fill_rgb(r, g, b);
        content.rect(0.0, 0.0, w, h + below).fill_nonzero();
        content
            .save_state()
            .transform([w, 0.0, 0.0, h, 0.0, below])
            .x_object(Name(b"Im0"))
            .restore_state();
        // Dark words on a light page, light ones on a dark page.
        let ink = if g > 0.4 { 0.0 } else { 1.0 };
        content.set_fill_rgb(ink, ink, ink);
        for (i, text) in lines.iter().enumerate() {
            let y = below - line * (i as f32 + 1.0);
            words(&mut content, text, (w / 2.0, y), how.size, fonts);
        }
        pdf.stream(contents, &content.finish());
        let mut p = pdf.page(page);
        p.media_box(Rect::new(0.0, 0.0, w, h + below))
            .parent(pages)
            .contents(contents);
        if how.show {
            if let Some(seconds) = how.every {
                p.duration(seconds.max(0.5));
            }
            if let Some(style) = how.change.style(kids.len()) {
                p.transition().style(style);
            }
        }
        for (name, id) in &made.images[..1] {
            p.resources().x_objects().pair(Name(name.as_bytes()), *id);
        }
        drop(p);
        kids.push(page);
    }
    if kids.is_empty() {
        let why = notes.first().cloned();
        return Err(IoError::Unsupported(
            why.unwrap_or_else(|| "There are no pictures.".into()),
        ));
    }
    {
        let mut c = pdf.catalog(catalog);
        c.pages(pages);
        if how.show {
            c.page_mode(PageMode::FullScreen);
        }
    }
    let count = kids.len() as i32;
    pdf.pages(pages).kids(kids).count(count);
    pdf.document_info(info).producer(TextStr("Photogon"));
    Ok((pdf.finish(), notes))
}
