//! Print resolution, XMP, EXIF, IPTC and the colour profile of a PSD.
//!
//! `ag-psd` models only resolution and XMP. EXIF (resource 1058), IPTC (1028)
//! and the ICC profile (1039) are read from the raw resource blocks.

use ag_psd::psd::{DimensionUnit, ImageResources, Psd, ResolutionInfo, ResolutionUnit};

use super::resources::blocks;
use crate::doc::{DocInfo, Document, Metadata};

const IPTC: u16 = 1028;
const ICC: u16 = 1039;
const EXIF: u16 = 1058;

/// Resources carrying the document's resolution and XMP packet.
pub fn resources(doc: &Document) -> ImageResources {
    let info = &doc.info;
    let dpi = f64::from(info.dpi);
    ImageResources {
        resolution_info: Some(ResolutionInfo {
            horizontal_resolution: dpi,
            horizontal_resolution_unit: ResolutionUnit::Ppi,
            width_unit: DimensionUnit::Inches,
            vertical_resolution: dpi,
            vertical_resolution_unit: ResolutionUnit::Ppi,
            height_unit: DimensionUnit::Inches,
        }),
        xmp_metadata: (!info.meta.xmp.is_empty())
            .then(|| String::from_utf8_lossy(&info.meta.xmp).into_owned()),
        global_angle: Some(f64::from(doc.extras.light.angle.round())),
        global_altitude: Some(f64::from(doc.extras.light.altitude.round())),
        ..ImageResources::default()
    }
}

/// Resolution, metadata and profile from an opened PSD.
pub fn read(psd: &Psd, bytes: &[u8]) -> DocInfo {
    let mut info = DocInfo::default();
    let mut meta = Metadata::default();
    if let Some(r) = psd
        .image_resources
        .as_ref()
        .and_then(|r| r.resolution_info.as_ref())
    {
        let dpi = match r.horizontal_resolution_unit {
            ResolutionUnit::Ppi => r.horizontal_resolution,
            ResolutionUnit::Ppcm => r.horizontal_resolution * 2.54,
        };
        if dpi > 0.0 {
            info.dpi = DocInfo::clean_dpi(dpi as f32);
        }
    }
    if let Some(xmp) = psd
        .image_resources
        .as_ref()
        .and_then(|r| r.xmp_metadata.as_ref())
    {
        meta.xmp = xmp.clone().into_bytes();
    }
    for (id, data) in blocks(bytes) {
        match id {
            EXIF => meta.exif = data.to_vec(),
            IPTC => meta.iptc = data.to_vec(),
            ICC if !data.is_empty() => info.icc = Some(std::sync::Arc::new(data.to_vec())),
            _ => {}
        }
    }
    info.meta = std::sync::Arc::new(meta);
    info
}
