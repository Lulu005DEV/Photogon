//! Writing a PDF with one page that holds the flattened picture (pdf-writer).
//!
//! The picture is an image, not live text or shapes, and the page is as
//! large as the picture is at its resolution. CMYK, Lab and spot colors stay
//! what they are.

mod image;
mod marks;
mod samples;
mod spaces;
mod tint;
mod x4;

use pdf_writer::types::ProcSet;
use pdf_writer::{Content, Name, Pdf, Ref, TextStr};

pub(super) use image::picture;

use super::{IoError, PdfPage, embed::Embed};
use crate::doc::Document;
use marks::Sheet;

/// Acrobat and others refuse pages larger than 200 inches.
const MAX_POINTS: f32 = 14_400.0;

/// Hands out the numbers of objects.
pub(super) struct Refs(i32);

impl Refs {
    pub fn starting_at(first: i32) -> Self {
        Self(first)
    }

    pub fn next(&mut self) -> Ref {
        self.0 += 1;
        Ref::new(self.0 - 1)
    }
}

/// The document as a PDF.
pub fn pdf(
    doc: &Document,
    embed: &Embed,
    wanted: PdfPage,
) -> Result<(Vec<u8>, Vec<String>), IoError> {
    let x4 = wanted.x4;
    let dpi = embed.dpi.max(1.0);
    let (page_w, page_h) = (
        doc.width as f32 * 72.0 / dpi,
        doc.height as f32 * 72.0 / dpi,
    );
    let mut notes = Vec::new();
    let sheet = Sheet::new([page_w, page_h], wanted);
    if page_w > MAX_POINTS || page_h > MAX_POINTS {
        notes.push(format!(
            "The page is {:.0} × {:.0} inches; some PDF programs refuse pages over 200 inches.",
            page_w / 72.0,
            page_h / 72.0
        ));
    }
    let mut refs = Refs::starting_at(1);
    let (catalog, pages, page) = (refs.next(), refs.next(), refs.next());
    let (contents, info) = (refs.next(), refs.next());
    let mut pdf = Pdf::new();
    pdf.set_version(1, 6);
    let intent = x4.then(|| x4::Intent::of(doc)).transpose()?;
    let made = picture(&mut pdf, &mut refs, doc, embed, x4)?;
    notes.extend(made.notes);
    pdf.pages(pages).kids([page]).count(1);
    let over = refs.next();
    {
        let mut p = pdf.page(page);
        p.media_box(sheet.media()).parent(pages).contents(contents);
        p.bleed_box(sheet.picture()).trim_box(sheet.trim());
        {
            let mut group = p.group();
            group.transparency();
            made.space.group(group.insert(Name(b"CS")));
        }
        let mut resources = p.resources();
        resources.proc_sets([ProcSet::Pdf, ProcSet::ImageColor]);
        if made.images.len() > 1 {
            resources.ext_g_states().pair(Name(b"Over"), over);
        }
        let mut objects = resources.x_objects();
        for (name, id) in &made.images {
            objects.pair(Name(name.as_bytes()), *id);
        }
    }
    if made.images.len() > 1 {
        // Inks that are printed over the picture without a gap in it. Those
        // who do not know about printing over see the same by multiplying.
        pdf.ext_graphics(over)
            .blend_mode(pdf_writer::types::BlendMode::Multiply)
            .overprint(true)
            .overprint_fill(true)
            .overprint_mode(pdf_writer::types::OverprintMode::IgnoreZeroChannel);
    }
    let mut content = Content::new();
    for (n, (name, _)) in made.images.iter().enumerate() {
        content.save_state();
        if n > 0 {
            content.set_parameters(Name(b"Over"));
        }
        content
            .transform([page_w, 0.0, 0.0, page_h, sheet.margin, sheet.margin])
            .x_object(Name(name.as_bytes()))
            .restore_state();
    }
    sheet.draw(&mut content);
    pdf.stream(contents, &content.finish());
    let meta = refs.next();
    let profile = refs.next();
    {
        let mut c = pdf.catalog(catalog);
        c.pages(pages);
        if let Some(intent) = &intent {
            c.metadata(meta);
            intent.write(&mut c.output_intents().push(), profile);
        }
    }
    match &intent {
        Some(intent) => intent.finish(&mut pdf, [info, meta, profile], doc)?,
        None => {
            pdf.document_info(info).producer(TextStr("Photogon"));
        }
    }
    Ok((pdf.finish(), notes))
}
