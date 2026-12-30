//! What an export carries besides pixels.

use super::meta;
use super::options::{MetaKeep, Options};
use crate::doc::Document;

/// Resolution, profile and metadata to write into a file.
#[derive(Clone, Copy)]
pub struct Embed<'a> {
    pub dpi: f32,
    pub exif: &'a [u8],
    pub xmp: &'a [u8],
    pub iptc: &'a [u8],
    pub icc: Option<&'a [u8]>,
    /// The saved paths as Photoshop's records.
    pub paths: &'a [u8],
}

/// What is made for one file and only lent to `Embed`.
#[derive(Default)]
pub struct Made {
    contact: Vec<u8>,
    paths: Vec<u8>,
}

impl<'a> Embed<'a> {
    /// The document's own facts, as far as the options ask for them;
    /// resolution always stays.
    pub fn of(doc: &'a Document, o: &Options, made: &'a mut Made) -> Self {
        let all = o.metadata == MetaKeep::All;
        let keep = |bytes: &'a [u8]| if all { bytes } else { &[] };
        if o.metadata == MetaKeep::Contact {
            made.contact = meta::contact::contact(&doc.info.meta);
        }
        if all && !doc.paths.is_empty() {
            made.paths = super::psd::paths_for_flat(doc);
        }
        let made: &'a Made = made;
        Self {
            dpi: doc.info.dpi,
            exif: keep(&doc.info.meta.exif),
            xmp: if all {
                &doc.info.meta.xmp
            } else {
                &made.contact
            },
            iptc: keep(&doc.info.meta.iptc),
            icc: doc
                .info
                .icc
                .as_deref()
                .map(Vec::as_slice)
                .filter(|_| o.profile),
            paths: &made.paths,
        }
    }
}
