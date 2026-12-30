//! Guides in a PSD (the grid and guides resource). Guides are kept both ways.
//! The grid spacing is a setting of the interface, not of the picture, so the
//! file's copy of it is neither read nor written.

use ag_psd::psd::{GridAndGuidesInformation, GuideDirection, GuideInfo, ImageResources, Psd};

use crate::doc::{Document, Guide, Orientation};

/// Puts the document's guides into the image resources.
pub fn write(doc: &Document, out: &mut ImageResources) {
    let guides: Vec<GuideInfo> = doc
        .extras
        .marks
        .guides
        .iter()
        .map(|g| GuideInfo {
            // The file counts in 32nds of a pixel.
            location: (f64::from(g.at) * 32.0).round() / 32.0,
            direction: match g.orientation {
                Orientation::Horizontal => GuideDirection::Horizontal,
                Orientation::Vertical => GuideDirection::Vertical,
            },
        })
        .collect();
    if !guides.is_empty() {
        out.grid_and_guides_information = Some(GridAndGuidesInformation {
            grid: None,
            guides: Some(guides),
        });
    }
}

/// Reads the guides of a file into the document.
pub fn read(psd: &Psd, doc: &mut Document) {
    let list = psd
        .image_resources
        .as_ref()
        .and_then(|r| r.grid_and_guides_information.as_ref())
        .and_then(|g| g.guides.as_ref());
    let canvas = doc.canvas();
    for info in list.into_iter().flatten() {
        let at = info.location as f32;
        let guide = match info.direction {
            GuideDirection::Horizontal => Guide::horizontal(at),
            GuideDirection::Vertical => Guide::vertical(at),
        };
        if guide.inside(canvas) {
            doc.extras.marks.add_guide(guide);
        }
    }
}
