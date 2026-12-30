//! The `.photogon` project format: a zip holding a JSON manifest and raw tiles.

mod extras;
mod info;
mod manifest;
mod planes;

use std::io::{Cursor, Read, Write};
use std::path::Path;
use std::sync::Arc;

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use manifest::{ChannelEntry, LayerEntry, Manifest, PLAIN, VERSION};

use super::{IoError, Loaded, write_atomic};
use crate::doc::{Channel, ChannelId, Document, Layer, LayerKind};
use crate::mode::{ColorMode, ModeRequest};

pub fn to_bytes(doc: &Document) -> Result<Vec<u8>, IoError> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut layers = Vec::new();
    for layer in doc.layers() {
        let pixels = planes::write_pixels(&mut zip, options, layer.id.0, &layer.pixels)?;
        let mask = match &layer.mask {
            Some(m) => Some(planes::write(&mut zip, options, layer.id.0, "m", m)?),
            None => None,
        };
        let filter_mask = match layer.filter_mask() {
            Some(m) => Some(planes::write(&mut zip, options, layer.id.0, "f", m)?),
            None => None,
        };
        layers.push(LayerEntry {
            id: layer.id,
            props: layer.props.clone(),
            pixels,
            mask,
            filter_mask,
        });
    }
    // Layer ids start at 1, so 0 is free for the selection.
    let selection = match &doc.selection {
        Some(s) => Some(planes::write(&mut zip, options, 0, "s", s)?),
        None => None,
    };
    let mut channels = Vec::new();
    for c in doc.channels() {
        channels.push(ChannelEntry {
            id: c.id.0,
            name: c.name.clone(),
            visible: c.visible,
            kind: c.kind.into(),
            plane: planes::write(&mut zip, options, c.id.0, "c", &c.plane)?,
        });
    }
    let own_values = matches!(
        doc.info.mode,
        ColorMode::Cmyk | ColorMode::Lab | ColorMode::Multichannel
    );
    let new = own_values || doc.info.linear || !doc.info.typed.is_empty();
    let mut manifest = Manifest {
        version: if new { VERSION } else { PLAIN },
        width: doc.width,
        height: doc.height,
        depth: doc.depth,
        dpi: doc.info.dpi,
        mode: (&doc.info.mode).into(),
        root: doc.root.clone(),
        active: doc.active,
        layers,
        paths: doc.paths.clone(),
        selection,
        channels,
        extras: extras::write(&mut zip, options, &doc.extras, &doc.unused_sources())?,
        linear: doc.info.linear,
        typed: doc.info.typed.iter().map(|(k, v)| (*k, *v)).collect(),
    };
    info::write(&mut zip, options, &doc.info)?;
    let mut json = serde_json::to_vec(&manifest)?;
    if !new && json.windows(FOUND.len()).any(|w| w == FOUND) {
        manifest.version = VERSION;
        json = serde_json::to_vec(&manifest)?;
    }
    zip.start_file("manifest.json", options)?;
    zip.write_all(&json)?;
    Ok(zip.finish()?.into_inner())
}

pub fn from_bytes(bytes: &[u8]) -> Result<Loaded, IoError> {
    let mut zip = ZipArchive::new(Cursor::new(bytes))?;
    let mut json = Vec::new();
    zip.by_name("manifest.json")?
        .take(64 << 20)
        .read_to_end(&mut json)?;
    let manifest: Manifest = serde_json::from_slice(&json)?;
    if manifest.version > VERSION {
        return Err(IoError::Unsupported(
            "this project was saved by a newer version of Photogon".into(),
        ));
    }
    let mut doc = Document::empty(manifest.width, manifest.height);
    doc.depth = manifest.depth;
    doc.info = info::read(&mut zip, manifest.dpi)?;
    doc.info.mode = manifest.mode.into();
    for entry in manifest.layers {
        let mut layer = Layer::raster(entry.id, "");
        layer.props = entry.props;
        layer.pixels = planes::read_pixels(&mut zip, entry.id.0, &entry.pixels)?;
        if let Some(info) = &entry.mask {
            layer.mask = Some(planes::read(&mut zip, entry.id.0, "m", info)?);
        }
        if let (Some(info), LayerKind::Smart(spec)) = (&entry.filter_mask, &mut layer.props.kind) {
            spec.filter_mask.plane = Some(planes::read(&mut zip, entry.id.0, "f", info)?);
        }
        doc.next_id = doc.next_id.max(entry.id.0 + 1);
        doc.layers.insert(entry.id, layer);
    }
    doc.root = manifest.root;
    doc.active = manifest.active;
    doc.paths = manifest.paths;
    if let Some(info) = &manifest.selection {
        // 0.2 could save a Quick Mask selection that read as selected
        // everywhere; keep only its part on the canvas.
        let plane = planes::read(&mut zip, 0, "s", info)?;
        doc.selection = Some(crate::select::bounded(plane, doc.canvas()));
    }
    for entry in &manifest.channels {
        doc.channels.push(Channel {
            id: ChannelId(entry.id),
            name: entry.name.clone(),
            kind: entry.kind.into(),
            visible: entry.visible,
            plane: planes::read(&mut zip, entry.id, "c", &entry.plane)?,
        });
        doc.next_channel = doc.next_channel.max(entry.id + 1);
    }
    doc.extras = extras::read(&mut zip, manifest.extras)?;
    doc.info.linear = manifest.linear;
    doc.info.typed = Arc::new(manifest.typed.into_iter().collect());
    let warnings = manifest::repair(&mut doc);
    let mut loaded = Loaded::new(doc, warnings);
    if manifest.version <= PLAIN {
        take_basic(&mut loaded);
    }
    Ok(loaded)
}

/// How a mask found by a model is named in the file.
const FOUND: &[u8] = b"\"Found\"";

/// Up to 0.3.3, CMYK, Lab and Multichannel pictures were stored as sRGB and
/// only shown in their mode. They become real ones, with the same profile.
fn take_basic(loaded: &mut Loaded) {
    let (request, name) = match loaded.doc.info.mode {
        ColorMode::Cmyk => (ModeRequest::Cmyk, "CMYK"),
        ColorMode::Lab => (ModeRequest::Lab, "Lab"),
        ColorMode::Multichannel => (ModeRequest::Multichannel, "Multichannel"),
        _ => return,
    };
    loaded.doc.info.mode = ColorMode::Rgb;
    loaded.doc.info.icc = None;
    let before = loaded.doc.clone();
    match loaded.doc.convert_mode(&request) {
        Ok(notes) => {
            loaded.warnings.extend(notes);
            loaded.warnings.push(format!(
                "This project was saved with the basic {name} mode of an earlier version, which stored \
                 RGB. It is real {name} now and should look the same. Undo goes back to RGB."
            ));
            loaded.before = Some(Box::new(before));
        }
        Err(e) => loaded.warnings.push(format!("It was opened as RGB: {e}")),
    }
}

pub fn save(doc: &Document, path: &Path) -> Result<Vec<String>, IoError> {
    write_atomic(path, &to_bytes(doc)?)?;
    Ok(Vec::new())
}

pub fn load(path: &Path) -> Result<Loaded, IoError> {
    from_bytes(&std::fs::read(path)?)
}
