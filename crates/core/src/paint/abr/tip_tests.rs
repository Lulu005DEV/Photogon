//! Records as they stand in brush files written by Photoshop.

use super::Pictures;
use super::tip_in::tip;
use crate::io::psd::for_brushes::{Desc, Val, record};
use crate::paint::tips::{Bundle, Point};
use crate::paint::{BrushSettings, TipKind};

fn read(d: &Desc) -> BrushSettings {
    let mut b = BrushSettings::default();
    let d = record(&d.block()).unwrap();
    assert_eq!(tip(&d, &mut b, &Pictures::default()), Ok(None));
    b
}

#[test]
fn bristles_are_parts_of_one_marked_as_percents() {
    let of = |scale: f32| {
        Desc::new("dBrush")
            .with("Shp ", Val::Int(6))
            .with("Dmtr", Val::px(36.0))
            .with("Dnst", Val::percent(0.27 * scale))
            .with("Lngt", Val::percent(1.37 * scale))
            .with("thickness", Val::percent(0.23 * scale))
            .with("stiffness", Val::percent(0.8 * scale))
            .with("Spcn", Val::percent(2.0))
    };
    for scale in [1.0, 100.0] {
        let b = read(&of(scale));
        let t = b.bristle;
        assert_eq!((b.tip, t.shape), (TipKind::Bristle, Bundle::FlatBlunt));
        assert_eq!((b.size, b.spacing), (36.0, 0.02));
        assert!((t.bristles - 0.27).abs() < 1e-4 && (t.length - 1.37).abs() < 1e-4);
        assert!((t.thickness - 0.23).abs() < 1e-4 && (t.stiffness - 0.8).abs() < 1e-4);
    }
}

#[test]
fn a_type_tells_a_point_from_a_spray_and_a_shape_which_point() {
    let of = |kind: i32, shape: i32| {
        Desc::new("dTips")
            .with("Dmtr", Val::px(25.0))
            .with("dtipsType", Val::Int(kind))
            .with("Shp ", Val::Int(shape))
            .with("dtipsHardness", Val::percent(48.0))
            .with("dtipsAirbrushSplatCount", Val::Int(200))
    };
    let b = read(&of(0, 3));
    assert_eq!(
        (b.tip, b.erodible.shape),
        (TipKind::Erodible, Point::Square)
    );
    assert!((b.erodible.softness - 0.52).abs() < 1e-4);
    let b = read(&of(1, 5));
    assert_eq!((b.tip, b.airbrush.drops), (TipKind::Airbrush, 200.0));
    assert!((b.hardness - 0.48).abs() < 1e-4);
}
