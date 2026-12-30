//! Vertical type, type masks and what text turns into: shapes, work paths
//! and colour emoji.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use photogon_core::doc::{Document, LayerKind, PathCmd, ShapeKind, TextSpec};
use photogon_core::select::SelectOp;
use photogon_core::text::{self, FontLibrary};
use photogon_core::vector::{bez_of, commands_of, pen_of};

fn line(text: &str) -> TextSpec {
    TextSpec {
        text: text.into(),
        family: "Outfit".into(),
        size: 60.0,
        transform: [1.0, 0.0, 0.0, 1.0, 300.0, 300.0],
        ..TextSpec::default()
    }
}

#[test]
fn vertical_type_stacks_upright_characters_in_columns() {
    let mut f = common::fonts();
    let mut spec = line("ABC\nDE");
    spec.vertical = true;
    let layout = f.layout(&spec);
    assert!(layout.vertical && layout.lines.len() == 2);
    let ys: Vec<f32> = layout.glyphs[..3].iter().map(|g| g.y).collect();
    assert!(
        ys.windows(2).all(|w| w[1] > w[0] + 50.0),
        "going down: {ys:?}"
    );
    let xs: Vec<f32> = layout.glyphs[..3].iter().map(|g| g.x).collect();
    assert!(
        xs.iter().all(|x| (x - xs[0]).abs() < 30.0),
        "one column: {xs:?}"
    );
    assert!(
        layout.glyphs[3].x < layout.glyphs[0].x - 40.0,
        "next column to the left"
    );
    assert_eq!(layout.lines[0].carets.len(), 4);
    let plane = f.render(&spec).alpha_bounds();
    assert!(plane.h > plane.w, "taller than wide: {plane:?}");
}

#[test]
fn a_type_mask_selects_the_letters() {
    let mut f = common::fonts();
    let mut doc = Document::new(600, 400, Some([255; 4]));
    let spec = line("MASK");
    assert!(text::to_selection(
        &mut doc,
        &mut f,
        &spec,
        SelectOp::Replace,
        0.0
    ));
    let sel = doc.selection.as_ref().expect("a selection");
    let covered: u64 = {
        let b = sel.content_bounds();
        (b.y..b.bottom())
            .flat_map(|y| (b.x..b.right()).map(move |x| (x, y)))
            .map(|(x, y)| u64::from(sel.get(x, y) > 127))
            .sum()
    };
    let drawn = f.render(&spec);
    let b = drawn.alpha_bounds();
    let inked = (b.y..b.bottom())
        .flat_map(|y| (b.x..b.right()).map(move |x| (x, y)))
        .filter(|&(x, y)| drawn.get(x, y)[3] > 127)
        .count() as u64;
    assert!(
        covered > 500 && covered.abs_diff(inked) * 20 < inked,
        "{covered} vs {inked}"
    );
}

#[test]
fn text_converts_to_shapes_and_a_work_path() {
    let mut f = common::fonts();
    let mut doc = Document::new(600, 400, Some([255; 4]));
    let mut spec = line("Two colors");
    spec.style_range(
        0..3,
        &photogon_core::doc::CharStyle {
            color: Some([255, 0, 0, 255]),
            ..Default::default()
        },
    );
    let id = doc.allocate_id();
    doc.insert_top(photogon_core::Layer::new(
        id,
        "Words",
        LayerKind::Text(Box::new(spec.clone())),
    ));
    photogon_core::transform::refresh(&mut doc, id, &mut f);
    let before = ink_of(&doc, id);
    assert!(text::to_work_path(&mut doc, &mut f, id));
    assert_eq!(doc.paths.len(), 1);
    assert!(doc.paths[0].subpaths.iter().all(|s| s.closed));
    assert!(
        doc.paths[0].subpaths.len() >= 8,
        "one closed outline per letter or hole"
    );
    let made = text::to_shapes(&mut doc, &mut f, id);
    assert_eq!(made.len(), 2, "red part and black part");
    assert_eq!(made[0], id);
    for &m in &made {
        assert!(matches!(
            doc.layer(m).unwrap().props.kind,
            LayerKind::Shape(_)
        ));
    }
    let LayerKind::Shape(shape) = &doc.layer(id).unwrap().props.kind else {
        panic!()
    };
    assert!(matches!(shape.kind, ShapeKind::Path { .. }));
    let after: u64 = made.iter().map(|&m| ink_of(&doc, m)).sum();
    assert!(
        after.abs_diff(before) * 25 < before,
        "same ink: {before} vs {after}"
    );
}

fn ink_of(doc: &Document, id: photogon_core::LayerId) -> u64 {
    let l = doc.layer(id).unwrap();
    let b = l.pixels.alpha_bounds();
    (b.y..b.bottom())
        .flat_map(|y| (b.x..b.right()).map(move |x| (x, y)))
        .map(|(x, y)| u64::from(l.pixels.get8(x, y)[3]))
        .sum()
}

#[test]
fn paths_convert_both_ways() {
    let cmds = vec![
        PathCmd::Move([0.0, 0.0]),
        PathCmd::Cubic([10.0, 0.0], [20.0, 10.0], [20.0, 20.0]),
        PathCmd::Line([0.0, 20.0]),
        PathCmd::Close,
        PathCmd::Move([50.0, 50.0]),
        PathCmd::Line([60.0, 50.0]),
    ];
    assert_eq!(commands_of(&bez_of(&cmds)), cmds);
    let pen = pen_of("P", &cmds);
    assert_eq!(pen.subpaths.len(), 2);
    assert!(pen.subpaths[0].closed && !pen.subpaths[1].closed);
    assert_eq!(pen.subpaths[0].anchors.len(), 3);
    assert_eq!(pen.subpaths[0].anchors[0].after, [10.0, 0.0]);
    assert_eq!(pen.subpaths[0].anchors[1].before, [20.0, 10.0]);
    assert_eq!(
        pen_of("P", &pen.commands()),
        pen,
        "the Pen path draws the same thing"
    );
}

#[test]
fn colour_emoji_are_drawn_in_colour_when_a_font_has_them() {
    const NOTO: &str = "/usr/share/fonts/truetype/noto/NotoColorEmoji.ttf";
    let Ok(data) = std::fs::read(NOTO) else {
        eprintln!("no color emoji font here, so color emoji were not exercised");
        return;
    };
    let mut f = FontLibrary::new(vec![data]);
    let spec = TextSpec {
        text: "\u{1f600}".into(),
        family: "Noto Color Emoji".into(),
        size: 64.0,
        transform: [1.0, 0.0, 0.0, 1.0, 100.0, 100.0],
        ..TextSpec::default()
    };
    let plane = f.render(&spec);
    let b = plane.alpha_bounds();
    assert!(b.w > 30 && b.h > 30, "an emoji is drawn: {b:?}");
    let coloured = (b.y..b.bottom())
        .flat_map(|y| (b.x..b.right()).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let p = plane.get(x, y);
            p[3] > 200 && (i32::from(p[0]) - i32::from(p[2])).abs() > 60
        })
        .count();
    assert!(
        coloured > 200,
        "yellow face, not a gray outline: {coloured} colored pixels"
    );
}
