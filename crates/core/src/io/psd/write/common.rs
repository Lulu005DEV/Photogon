//! The small blocks that say how a layer is mixed, locked, marked and moved.

use super::Block;
use super::desc::{Desc, Val};
use super::modes::letters;
use super::out::Out;
use super::record::Shape;
use crate::doc::{Artboard, BlendIf, BlendRange, Knockout, Layer, LayerKind};

fn flag(key: &[u8; 4], on: bool) -> Block {
    (*key, vec![u8::from(on), 0, 0, 0])
}

/// The file's number for a layer.
pub fn number(id: u32) -> Block {
    (*b"lyid", id.to_be_bytes().to_vec())
}

pub fn name(layer: &Layer) -> Block {
    let mut out = Out::default();
    out.unicode_bare(&layer.props.name);
    out.pad(0, 4);
    (*b"luni", out.bytes)
}

/// Fill opacity, knockout, channels and what a style covers.
pub fn blending(layer: &Layer) -> Vec<Block> {
    let adv = &layer.props.advanced;
    let mut out = vec![
        flag(b"clbl", adv.clipped_group),
        flag(b"infx", adv.interior_group),
        (
            *b"knko",
            vec![
                match adv.knockout {
                    Knockout::None => 0,
                    Knockout::Shallow => 1,
                    Knockout::Deep => 2,
                },
                0,
                0,
                0,
            ],
        ),
    ];
    if adv.fill < 1.0 {
        let fill = (adv.fill.clamp(0.0, 1.0) * 255.0).round() as u8;
        out.push((*b"iOpa", vec![fill, 0, 0, 0]));
    }
    if !adv.transparency_shapes {
        out.push(flag(b"tsly", false));
    }
    if adv.mask_hides {
        out.push(flag(b"lmgm", true));
    }
    if adv.vector_mask_hides {
        out.push(flag(b"vmgm", true));
    }
    let off = (0..4u32).filter(|&c| !adv.touches(c as usize));
    let off: Vec<u8> = off.flat_map(u32::to_be_bytes).collect();
    if !off.is_empty() {
        out.push((*b"brst", off));
    }
    out
}

/// Where patterns of the layer count from.
pub fn point((x, y): (f64, f64)) -> Block {
    let mut out = Out::default();
    out.f64(x);
    out.f64(y);
    (*b"fxrp", out.bytes)
}

/// Locks and the color label.
pub fn marks(layer: &Layer) -> Vec<Block> {
    let l = layer.props.locks;
    let locks = u32::from(l.transparency) | u32::from(l.pixels) << 1 | u32::from(l.position) << 2;
    let mut label = u16::from(layer.props.label).to_be_bytes().to_vec();
    label.resize(8, 0);
    vec![(*b"lspf", locks.to_be_bytes().to_vec()), (*b"lclr", label)]
}

/// What makes a record the head or the end of a group.
pub fn divider(kind: u32, layer: Option<&Layer>) -> Block {
    let mut out = Out::default();
    out.u32(kind);
    if let Some(layer) = layer {
        out.put(b"8BIM");
        out.put(letters(layer.props.blend));
    }
    (*b"lsct", out.bytes)
}

fn range(out: &mut Out, r: BlendRange) {
    [r.lo, r.lo_soft, r.hi_soft, r.hi]
        .into_iter()
        .for_each(|v| out.u8(v));
}

/// Blend If: the mixture of all channels, each channel, and one more that
/// always is whole.
pub fn blend_if(b: &BlendIf, shape: Shape) -> Vec<u8> {
    let mut out = Out::default();
    for i in 0..4 {
        range(&mut out, b.this[i]);
        range(&mut out, b.under[i]);
    }
    if shape.colors() == 4 {
        range(&mut out, b.black[0]);
        range(&mut out, b.black[1]);
    }
    range(&mut out, BlendRange::FULL);
    range(&mut out, BlendRange::FULL);
    out.bytes
}

pub fn artboard(board: &Artboard) -> Block {
    let num = |v: i32| Val::Num(f64::from(v));
    let r = board.rect();
    let rect = Desc::new("classFloatRect")
        .with("Top ", num(r.y))
        .with("Left", num(r.x))
        .with("Btom", num(r.bottom()))
        .with("Rght", num(r.right()));
    // 1 white, 2 black, 3 clear, 4 a color of its own.
    let kind = match board.background {
        None => 3,
        Some([255, 255, 255, _]) => 1,
        Some([0, 0, 0, _]) => 2,
        Some(_) => 4,
    };
    let color = board.background.unwrap_or([255; 4]);
    let d = Desc::new("artboard")
        .with("artboardRect", Val::Obj(rect))
        .with("guideIndeces", Val::List(Vec::new()))
        .with("artboardPresetName", Val::text(""))
        .with("Clr ", super::color::color(color))
        .with("artboardBackgroundType", Val::Int(kind));
    (*b"artb", d.block())
}

/// The block for the whole file that tells Photoshop it has artboards.
pub fn artboards(count: usize) -> Block {
    let yes = Val::Bool(true);
    let zero = || Val::point("Pnt ", 0.0, 0.0);
    let d = Desc::new("null")
        .with("Cnt ", Val::Int(count as i32))
        .with("autoExpandOffset", zero())
        .with("origin", zero())
        .with("autoExpandEnabled", yes.clone())
        .with("autoNestEnabled", yes.clone())
        .with("autoPositionEnabled", yes.clone())
        .with("shrinkwrapOnSaveEnabled", yes)
        .with(
            "docDefaultNewArtboardBackgroundColor",
            super::color::color([255; 4]),
        )
        .with("docDefaultNewArtboardBackgroundType", Val::Int(1));
    (*b"artd", d.block())
}

/// Pixels that do not show by themselves: Photoshop draws them again from
/// the layer's settings.
pub fn drawn(kind: &LayerKind) -> bool {
    !matches!(kind, LayerKind::Raster | LayerKind::Smart(_))
}
