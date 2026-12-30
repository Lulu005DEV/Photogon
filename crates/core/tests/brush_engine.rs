//! 0.3 Phase 19.3: dual tips and textures in every mode, special tips,
//! smoothing, and what a pen drives.

#![allow(clippy::unwrap_used)]

use photogon_core::paint::tips::{Bundle, Point};
use photogon_core::paint::{
    BrushSettings, Control, Dual, Meeting, Pen, Stroke, StrokeKit, StrokeMode, Texture, TipKind,
    Turning,
};
use photogon_core::{Document, LayerId};

const INK: [u8; 4] = [0, 0, 0, 255];

fn page() -> (Document, LayerId) {
    let mut doc = Document::new(300, 120, None);
    let id = doc.active.unwrap();
    doc.layer_mut(id).unwrap().props.background = false;
    (doc, id)
}

/// A line from 40, 60 to 260, 60, and what it leaves.
fn line(brush: BrushSettings, pens: (Pen, Pen)) -> Vec<u8> {
    let (mut doc, id) = page();
    let kit = StrokeKit {
        pen: Some(pens.0),
        ..StrokeKit::default()
    };
    let mode = StrokeMode::Paint(INK);
    let mut s = Stroke::begin_with(&mut doc, id, mode, brush, kit, (40.0, 60.0)).unwrap();
    s.line_to_with(&mut doc, (260.0, 60.0), pens.1);
    s.finish(&mut doc);
    let layer = doc.layer(id).unwrap();
    let canvas = doc.canvas();
    layer.read_canvas8(canvas).iter().map(|p| p[3]).collect()
}

fn ink(px: &[u8]) -> f32 {
    px.iter().map(|v| f32::from(*v)).sum::<f32>() / 255.0
}

/// How tall the line is at `x`.
fn tall(px: &[u8], x: usize) -> usize {
    (0..120).filter(|y| px[y * 300 + x] > 127).count()
}

fn hard(size: f32) -> BrushSettings {
    BrushSettings {
        size,
        hardness: 1.0,
        ..BrushSettings::default()
    }
}

const MOUSE: (Pen, Pen) = (
    Pen {
        pressure: 1.0,
        tilt: None,
        rotation: None,
        wheel: None,
    },
    Pen {
        pressure: 1.0,
        tilt: None,
        rotation: None,
        wheel: None,
    },
);

#[test]
fn every_way_a_texture_can_meet_the_paint_is_its_own() {
    let mut seen: Vec<(Meeting, f32)> = Vec::new();
    for (mode, _) in Meeting::ALL {
        let mut b = hard(40.0);
        b.hardness = 0.3;
        b.opacity = 1.0;
        b.flow = 0.35;
        b.texture = Texture {
            enabled: true,
            mode,
            depth: 0.8,
            ..Texture::default()
        };
        let much = ink(&line(b, MOUSE));
        let plain = BrushSettings {
            texture: Texture::default(),
            ..b
        };
        assert!(much > 100.0, "{mode:?} leaves paint: {much}");
        assert_ne!(much, ink(&line(plain, MOUSE)), "{mode:?} does something");
        seen.push((mode, much));
    }
    // Subtract and Linear Burn are the same thing for a mask.
    let different = seen.iter().filter(|(m, v)| {
        let twin = |o: &&(Meeting, f32)| o.0 != *m && (o.1 - v).abs() < 0.5;
        seen.iter().find(twin).is_none()
    });
    assert!(different.count() >= 8, "{seen:?}");
}

#[test]
fn a_texture_in_each_tip_can_change_its_depth_with_the_pen() {
    let mut b = hard(40.0);
    b.texture = Texture {
        enabled: true,
        each_tip: true,
        depth_control: Control::Pressure,
        ..Texture::default()
    };
    b.spacing = 1.0;
    let px = line(b, (Pen::pressed(0.0), Pen::pressed(1.0)));
    let part = |from: usize| {
        let row = (45..75).flat_map(|y| (from..from + 40).map(move |x| (x, y)));
        row.map(|(x, y): (usize, usize)| f32::from(px[y * 300 + x]))
            .sum::<f32>()
    };
    assert!(part(45) > part(215) * 1.15, "{} {}", part(45), part(215));
}

#[test]
fn every_way_two_tips_can_meet_is_painted() {
    let plain = ink(&line(hard(40.0), MOUSE));
    for (mode, name) in Meeting::DUAL {
        let mut b = hard(40.0);
        b.hardness = 0.2;
        b.dual = Dual {
            enabled: true,
            mode,
            size: 14.0,
            spacing: 1.2,
            hardness: 0.4,
            ..Dual::default()
        };
        let much = ink(&line(b, MOUSE));
        assert!(much > 30.0 && much < plain, "{name}: {much} of {plain}");
    }
}

#[test]
fn bristles_points_and_spray_all_paint() {
    for tip in [TipKind::Bristle, TipKind::Erodible, TipKind::Airbrush] {
        let mut b = hard(40.0);
        b.tip = tip;
        let much = ink(&line(b, MOUSE));
        assert!(much > 200.0, "{tip:?}: {much}");
    }
    // Stiff bristles leave streaks: along the line it is even, across it not.
    let mut b = hard(50.0);
    b.tip = TipKind::Bristle;
    b.bristle.shape = Bundle::FlatBlunt;
    b.bristle.stiffness = 1.0;
    b.bristle.bristles = 0.05;
    b.bristle.thickness = 0.1;
    b.angle = 90.0;
    let px = line(b, MOUSE);
    let column: Vec<u8> = (35..85).map(|y| px[y * 300 + 150]).collect();
    let turns = column
        .windows(2)
        .filter(|w| (w[0] > 90) != (w[1] > 90))
        .count();
    assert!(turns >= 4, "{turns} edges across");
}

#[test]
fn a_soft_point_gets_wider_along_the_line_and_stays_so() {
    let mut b = hard(40.0);
    b.tip = TipKind::Erodible;
    b.erodible.shape = Point::Point;
    b.erodible.softness = 1.0;
    b.spacing = 0.05;
    let (mut doc, id) = page();
    let mode = StrokeMode::Paint(INK);
    let mut s = Stroke::begin(&mut doc, id, mode.clone(), b, (30.0, 60.0)).unwrap();
    for n in 0..12 {
        let x = if n % 2 == 0 { 270.0 } else { 30.0 };
        s.line_to(&mut doc, (x, 60.0));
    }
    assert!(s.wear() > 0.5, "{}", s.wear());
    let worn = s.wear();
    s.finish(&mut doc);
    let touch = |wear: f32| {
        let (mut doc, id) = page();
        let kit = StrokeKit {
            wear,
            ..StrokeKit::default()
        };
        Stroke::begin_with(&mut doc, id, mode.clone(), b, kit, (100.0, 60.0)).unwrap();
        let canvas = doc.canvas();
        let px = doc.layer(id).unwrap().read_canvas8(canvas);
        px.iter().filter(|p| p[3] > 127).count()
    };
    assert!(
        touch(worn) > touch(0.0) * 3,
        "{} {}",
        touch(worn),
        touch(0.0)
    );
}

#[test]
fn a_pen_drives_size_roundness_and_turn() {
    let mut b = hard(40.0);
    b.dynamics.size = Control::Pressure;
    let px = line(b, (Pen::pressed(0.1), Pen::pressed(1.0)));
    // It grows all along the line, not in steps.
    let sizes: Vec<usize> = [60, 110, 160, 210].map(|x| tall(&px, x)).to_vec();
    assert!(sizes.windows(2).all(|w| w[0] + 4 < w[1]), "{sizes:?}");

    let leaning = |x: f32| Pen {
        tilt: Some((x, 0.0)),
        ..Pen::pressed(1.0)
    };
    let mut b = hard(40.0);
    b.dynamics.size = Control::Tilt;
    let low = tall(&line(b, (leaning(0.25), leaning(0.25))), 150);
    let high = tall(&line(b, (leaning(1.0), leaning(1.0))), 150);
    assert!(low < 14 && high >= 39, "{low} {high}");
    assert!(
        tall(&line(b, MOUSE), 150) >= 39,
        "a mouse has the full size"
    );

    // A flat tip that is turned with the pen.
    let turned = |r: f32| Pen {
        rotation: Some(r),
        ..Pen::pressed(1.0)
    };
    let mut b = hard(40.0);
    b.roundness = 0.1;
    b.spacing = 0.02;
    b.dynamics.angle = Turning::Rotation;
    let across = tall(&line(b, (turned(90.0), turned(90.0))), 150);
    let along = tall(&line(b, (turned(0.0), turned(0.0))), 150);
    assert!(across > 34 && along < 8, "{across} {along}");
}
