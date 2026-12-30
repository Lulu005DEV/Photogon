//! Which of a layer's blocks from the file it came from can go back as they
//! were: those about parts of the layer that did not change.

use std::collections::HashMap;

use super::super::Warnings;
use super::Block;
use crate::doc::kept::{KeptBlock, KeptFile, KeptLayer};
use crate::doc::{Document, Layer, LayerId, LayerKind};

/// The part of a layer that a block is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Name,
    /// Text, shape, fill, smart object, adjustment: what the layer shows.
    Content,
    Style,
    Blending,
    /// Locks and the color label.
    Marks,
    Group,
    Artboard,
    /// Numbers, times and comps; dealt with apart.
    Apart,
    /// Nothing Photogon knows about.
    Unknown,
}

fn part(key: &[u8; 4]) -> Part {
    match key {
        b"luni" => Part::Name,
        b"TySh" | b"tySh" | b"SoCo" | b"GdFl" | b"PtFl" | b"vscg" | b"vstk" | b"vogk" | b"vowv"
        | b"vmsk" | b"vsms" | b"SoLd" | b"SoLE" | b"PlLd" | b"plLd" | b"brit" | b"CgEd"
        | b"levl" | b"curv" | b"expA" | b"vibA" | b"hue " | b"hue2" | b"blnc" | b"blwh"
        | b"phfl" | b"mixr" | b"clrL" | b"nvrt" | b"post" | b"thrs" | b"grdm" | b"selc"
        | b"Txt2" | b"sn2P" => Part::Content,
        b"lrFX" | b"lfx2" | b"lfxs" | b"lmfx" | b"plFX" => Part::Style,
        b"clbl" | b"infx" | b"knko" | b"iOpa" | b"tsly" | b"lmgm" | b"vmgm" | b"brst" => {
            Part::Blending
        }
        b"lspf" | b"lclr" => Part::Marks,
        b"lsct" | b"lsdk" => Part::Group,
        b"artb" | b"artd" | b"abdd" => Part::Artboard,
        b"lyid" | b"shmd" | b"lnsr" | b"lyvr" | b"fxrp" => Part::Apart,
        _ => Part::Unknown,
    }
}

/// The layer's props with what is written elsewhere left out, for telling
/// whether what it shows is the same.
fn same_kind(a: &Layer, b: &Layer) -> bool {
    match (&a.props.kind, &b.props.kind) {
        (LayerKind::Group { .. }, LayerKind::Group { .. }) => true,
        (x, y) => x == y,
    }
}

/// Which parts of a layer are as they were in the file.
#[derive(Clone, Copy, Debug)]
pub struct Same {
    name: bool,
    content: bool,
    style: bool,
    blending: bool,
    marks: bool,
    artboard: bool,
}

impl Same {
    pub fn of(doc: &Document, file: &KeptFile, now: &Layer, was: &Layer) -> Self {
        let (p, q) = (&now.props, &was.props);
        let place = file.size == (doc.width, doc.height) && p.offset == q.offset;
        let smart = match &p.kind {
            LayerKind::Smart(s) => doc
                .source(s.source)
                .is_some_and(|s| file.source(s).is_some()),
            _ => true,
        };
        Self {
            name: p.name == q.name,
            content: place
                && smart
                && same_kind(now, was)
                && p.vector_mask == q.vector_mask
                && now.pixels.same_as(&was.pixels),
            style: p.effects == q.effects,
            blending: p.advanced == q.advanced,
            marks: p.locks == q.locks && p.label == q.label,
            artboard: p.artboard == q.artboard,
        }
    }

    /// Nothing that a warning could be about has changed.
    fn whole(self) -> bool {
        self.content && self.style && self.blending
    }

    fn part(self, part: Part) -> bool {
        match part {
            Part::Name => self.name,
            Part::Content => self.content,
            Part::Style => self.style,
            Part::Blending => self.blending,
            Part::Marks => self.marks,
            Part::Artboard => self.artboard,
            Part::Group | Part::Apart => false,
            Part::Unknown => self.whole(),
        }
    }
}

/// How every layer compares with the file.
#[derive(Default)]
pub struct Compared {
    same: HashMap<LayerId, Same>,
    /// Every text layer is as it was in the file.
    pub texts: bool,
}

impl Compared {
    pub fn of(doc: &Document, file: Option<&KeptFile>) -> Self {
        let mut out = Self {
            texts: true,
            ..Self::default()
        };
        for now in doc.layers() {
            let was = file.and_then(|f| Some((f, f.layers.get(&now.id)?)));
            let same = was.map(|(f, was)| Same::of(doc, f, now, &was.was));
            if matches!(now.props.kind, LayerKind::Text(_)) {
                out.texts &= same.is_some_and(|s| s.content);
            }
            out.same.extend(same.map(|s| (now.id, s)));
        }
        // The path of a text is in a block about all texts at once, which goes
        // when one of them changes.
        for now in doc.layers().filter(|_| !out.texts) {
            if matches!(&now.props.kind, LayerKind::Text(t) if t.on_path.is_some())
                && let Some(same) = out.same.get_mut(&now.id)
            {
                same.content = false;
            }
        }
        out
    }

    pub fn get(&self, id: LayerId) -> Option<Same> {
        self.same.get(&id).copied()
    }

    /// Its old blocks are written back, so there is nothing to say about it.
    pub fn quiet(&self, id: LayerId) -> bool {
        self.get(id).is_some_and(Same::whole)
    }
}

/// The layer's blocks: the old ones for what did not change, `new` for the
/// rest, and a word about what gets lost.
pub fn merge(
    kept: &KeptLayer,
    same: Same,
    new: Vec<Block>,
    name: &str,
    warnings: &mut Warnings,
) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    for (key, data) in &kept.blocks {
        let own = part(key);
        if same.part(own) {
            out.push((*key, data.clone()));
        } else if own == Part::Unknown {
            let key = String::from_utf8_lossy(key);
            warnings.layer(
                &format!("Settings from the PSD that Photogon does not know ({key}) are lost, because the layer was changed"),
                name,
            );
        }
    }
    let had = |p: Part| same.part(p);
    out.extend(new.into_iter().filter(|(key, _)| !had(part(key))));
    out
}

/// What a layer's metadata block held apart from layer comps.
pub fn metadata(blocks: &[KeptBlock]) -> Vec<(Vec<u8>, bool)> {
    let Some((_, data)) = blocks.iter().find(|b| b.0 == *b"shmd") else {
        return Vec::new();
    };
    let mut c = super::super::raw::Cursor::new(data);
    let count = c.u32().unwrap_or(0).min(1000);
    let mut out = Vec::new();
    for _ in 0..count {
        let from = c.rest();
        let (Some(_), Some(key), Some(_)) = (c.tag(), c.tag(), c.u32()) else {
            break;
        };
        if c.section(false).is_none() {
            break;
        }
        let long = from.len() - c.left();
        out.push((from[..long].to_vec(), &key == b"cmls"));
    }
    out
}
