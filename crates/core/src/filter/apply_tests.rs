use super::*;
use crate::doc::Layer;
use crate::filter::fx::{Fx, FxKind};
use crate::mode::ColorMode;

/// A picture with grain, edges and colour, a little larger than the canvas.
fn picture() -> (Document, LayerId) {
    let (w, h) = (150, 170);
    let mut doc = Document::new(w as u32 - 10, h as u32 - 10, None);
    let mut layer = Layer::raster(doc.allocate_id(), "a");
    let rect = IRect::new(-4, -6, w, h);
    let data: Vec<[u8; 4]> = (0..w * h)
        .map(|i| {
            let (x, y) = (i % w, i / w);
            let grain = ((x * 7919 + y * 104_729) % 97) as u8;
            let block = if (x / 23 + y / 31) % 2 == 0 { 150 } else { 20 };
            [block + grain, 90 + grain / 2, (x + y) as u8 / 2, 255]
        })
        .collect();
    layer.write_canvas8(rect, &data);
    let id = doc.insert_top(layer);
    (doc, id)
}

/// The largest difference between working in bands and all at once.
fn apart(filter: Filter) -> f32 {
    let (base, id) = picture();
    let run = |band| {
        let mut doc = base.clone();
        in_bands(&mut doc, id, filter, None, |_| band);
        doc.layer(id).map(|l| l.read_canvas(base.canvas()))
    };
    let (a, b) = (
        run(48).unwrap_or_default(),
        run(100_000).unwrap_or_default(),
    );
    assert_eq!(a.len(), b.len());
    let differ =
        |(p, q): (&[f32; 4], &[f32; 4])| (0..4).map(|k| (p[k] - q[k]).abs()).fold(0.0, f32::max);
    a.iter().zip(&b).map(differ).fold(0.0, f32::max)
}

#[test]
fn bands_make_the_same_picture_as_all_at_once() {
    let mut wrong = Vec::new();
    for &kind in FxKind::ALL {
        let d = apart(Filter::Fx(Fx::new(kind)));
        if d > 0.0081 {
            wrong.push(format!("{} {d:.3}", kind.spec().name));
        }
    }
    let others = [
        Filter::GaussianBlur { radius: 3.0 },
        Filter::GaussianBlur { radius: 7.0 },
        Filter::BoxBlur { radius: 5 },
        Filter::MotionBlur {
            angle: 30.0,
            distance: 20,
        },
        Filter::Sharpen { amount: 1.0 },
        Filter::UnsharpMask {
            radius: 3.0,
            amount: 1.0,
            threshold: 2,
        },
        Filter::HighPass { radius: 4.0 },
        Filter::AddNoise {
            amount: 0.2,
            gaussian: true,
            monochrome: false,
        },
        Filter::Median { radius: 3 },
        Filter::Mosaic { cell: 11 },
        Filter::Emboss {
            angle: 45.0,
            height: 3.0,
            amount: 1.0,
        },
        Filter::FindEdges,
        Filter::Vignette { amount: 0.5 },
    ];
    for f in others {
        let d = apart(f);
        if d > 0.0081 {
            wrong.push(format!("{f:?} {d:.3}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn one_channel_stays_one_channel() {
    let mut doc = Document::new(60, 60, Some([120, 120, 120, 255]));
    doc.info.mode = ColorMode::Gray;
    let id = doc.active.unwrap_or(LayerId(0));
    let mut noisy = doc.clone();
    let noise = Filter::AddNoise {
        amount: 0.3,
        gaussian: false,
        monochrome: false,
    };
    assert!(apply_to_layer(&mut noisy, id, noise));
    let canvas = doc.canvas();
    let read = |d: &Document| {
        d.layer(id)
            .map(|l| l.read_canvas(canvas))
            .unwrap_or_default()
    };
    assert!(read(&noisy).iter().all(|p| p[0] == p[1] && p[1] == p[2]));
    let dots = Filter::Fx(Fx::new(FxKind::Mezzotint));
    assert!(apply_to_layer(&mut doc, id, dots));
    let gray = |p: &&[f32; 4]| p[0] > 0.01 && p[0] < 0.99;
    let px = read(&doc);
    assert_eq!(px.iter().filter(gray).count(), 0, "only black and white");
    assert!(px.iter().any(|p| p[0] < 0.5) && px.iter().any(|p| p[0] > 0.5));
}

#[test]
fn nothing_comes_in_from_beyond_a_sheet() {
    let mut doc = Document::new(60, 40, Some([100, 100, 100, 255]));
    let multi = crate::mode::ModeRequest::Multichannel;
    assert!(doc.convert_mode(&multi).is_ok());
    let id = doc.active.unwrap_or(LayerId(0));
    let canvas = doc.canvas();
    let read = |d: &Document| {
        d.layer(id)
            .map(|l| l.read_canvas(canvas))
            .unwrap_or_default()
    };
    let before = read(&doc);
    assert!(apply_to_layer(
        &mut doc,
        id,
        Filter::GaussianBlur { radius: 4.0 }
    ));
    let after = read(&doc);
    let far = before.iter().zip(&after).map(|(a, b)| (a[0] - b[0]).abs());
    assert!(far.fold(0.0, f32::max) < 0.005);
}
