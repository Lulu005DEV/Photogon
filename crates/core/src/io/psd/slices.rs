//! Slices and counts in a PSD. Colour samplers, the ruler and notes cannot be
//! stored: `ag-psd` does not model samplers or the ruler, and it skips the
//! annotation block (notes) when reading and writing.

use ag_psd::psd::{
    CountInformation, ImageResources, LtrbBounds, PointF, Psd, Rgb, Rgba, Slice as PsdSlice,
    SliceAlignment, SliceBackgroundColorType, SliceGroup, SliceOrigin, SliceType,
};

use super::Warnings;
use crate::doc::{Document, SliceFormat};
use crate::geom::IRect;

fn bounds(rect: IRect) -> LtrbBounds {
    LtrbBounds {
        left: f64::from(rect.x),
        top: f64::from(rect.y),
        right: f64::from(rect.right()),
        bottom: f64::from(rect.bottom()),
    }
}

fn slice(id: u32, name: &str, rect: IRect) -> PsdSlice {
    PsdSlice {
        id: f64::from(id),
        group_id: 1.0,
        origin: Some(SliceOrigin::UserGenerated),
        associated_layer_id: 0.0,
        name: Some(name.to_owned()),
        slice_type: Some(SliceType::Image),
        bounds: bounds(rect),
        horizontal_alignment: Some(SliceAlignment::Default),
        vertical_alignment: Some(SliceAlignment::Default),
        background_color_type: Some(SliceBackgroundColorType::None),
        background_color: Rgba::default(),
        ..PsdSlice::default()
    }
}

/// Puts slices and counts into the image resources, and says what else
/// the file cannot hold.
pub fn write(doc: &Document, out: &mut ImageResources, warnings: &mut Warnings) {
    let marks = &doc.extras.marks;
    if !marks.slices.is_empty() {
        out.slices = Some(vec![SliceGroup {
            bounds: bounds(doc.canvas()),
            group_name: String::new(),
            slices: marks
                .slices
                .iter()
                .map(|s| slice(s.id, &s.name, s.rect))
                .collect(),
        }]);
        if marks.slices.iter().any(|s| s.format != SliceFormat::Png) {
            warnings.file("Slice export formats are not saved in PSD files (slices open as PNG)");
        }
    }
    if !marks.counts.is_empty() {
        out.count_information = Some(vec![CountInformation {
            color: Rgb {
                r: 255.0,
                g: 0.0,
                b: 0.0,
            },
            name: "Count Group 1".into(),
            size: 5.0,
            font_size: 18.0,
            visible: true,
            points: marks
                .counts
                .iter()
                .map(|&(x, y)| PointF {
                    x: f64::from(x),
                    y: f64::from(y),
                })
                .collect(),
        }]);
    }
    if !marks.samplers.is_empty() {
        warnings.file("Color samplers are not saved in PSD files");
    }
    if marks.ruler.is_some() {
        warnings.file("The ruler line is not saved in PSD files");
    }
}

/// Slices and counts from an opened PSD; says what was left behind.
pub fn read(psd: &Psd, doc: &mut Document, warnings: &mut Warnings) {
    let canvas = doc.canvas();
    let marks = &mut doc.extras.marks;
    let resources = psd.image_resources.as_ref();
    let groups = resources.and_then(|r| r.slices.as_ref());
    for source in groups.into_iter().flatten().flat_map(|g| &g.slices) {
        let b = source.bounds;
        let rect =
            IRect::from_corners(b.left as i32, b.top as i32, b.right as i32, b.bottom as i32);
        // The slice that Photoshop makes for the whole picture is not a
        // user's slice; neither are the ones it makes around theirs.
        let user = source.origin == Some(SliceOrigin::UserGenerated);
        if !user || source.slice_type == Some(SliceType::NoImage) {
            continue;
        }
        if let Some(id) = marks.add_slice(rect, canvas, SliceFormat::Png)
            && let Some(name) = source.name.as_ref().filter(|n| !n.is_empty())
            && let Some(added) = marks.slice_mut(id)
        {
            added.name.clone_from(name);
        }
    }
    let counts = resources.and_then(|r| r.count_information.as_ref());
    if counts.is_some_and(|c| c.len() > 1) {
        warnings.file("The count groups were merged into one list of counts.");
    }
    for item in counts.into_iter().flatten().flat_map(|c| &c.points) {
        marks
            .counts
            .push((item.x.round() as i32, item.y.round() as i32));
    }
    marks.clip(canvas);
}
