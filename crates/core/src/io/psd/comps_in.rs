//! The layer comps of a PSD.

use ag_psd::descriptor::{Descriptor, DescriptorValue as V, read_version_and_descriptor};
use ag_psd::reader::PsdReader;

use super::raw::{Cursor, Raw};
use super::settings::{number, yes};
use crate::doc::{CompState, Document, LayerComp, LayerId};

const COMPS: u16 = 1065;

/// A layer's places in the comps: which comps, whether it shows, and how far
/// it is moved there.
struct Setting {
    comps: Vec<i32>,
    visible: Option<bool>,
    offset: Option<(i32, i32)>,
}

fn setting(d: &Descriptor) -> Setting {
    let comps = match d.get("compList") {
        Some(V::List(all)) => all
            .iter()
            .filter_map(|v| match v {
                V::Integer(v) => Some(*v),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    };
    Setting {
        comps,
        visible: yes(d, "enab"),
        offset: match d.get("Ofst") {
            Some(V::Descriptor(o)) => {
                let at = |k| number(o, k).map(|v| v.round() as i32);
                at("Hrzn").zip(at("Vrtc"))
            }
            _ => None,
        },
    }
}

/// The comp settings in a layer's metadata block.
fn settings(block: &[u8]) -> Vec<Setting> {
    let mut c = Cursor::new(block);
    let count = c.u32().unwrap_or(0);
    for _ in 0..count.min(1000) {
        let (Some(_), Some(key), Some(_)) = (c.tag(), c.tag(), c.u32()) else {
            break;
        };
        let Some(data) = c.section(false) else { break };
        if &key != b"cmls" {
            continue;
        }
        let mut reader = PsdReader::new(data.rest(), None, None);
        let Ok(d) = read_version_and_descriptor(&mut reader) else {
            continue;
        };
        if let Some(V::List(all)) = d.get("layerSettings") {
            let own = all.iter().filter_map(|v| match v {
                V::Descriptor(d) => Some(setting(d)),
                _ => None,
            });
            return own.collect();
        }
    }
    Vec::new()
}

/// One comp of the file's list: its number, name, comment and what it keeps
/// (1 which layers show, 2 where they lie, 4 how they look).
struct Listed {
    id: i32,
    name: String,
    comment: String,
    keeps: i32,
}

/// The file's comps, and which of them it shows now.
fn listed(raw: &Raw) -> Option<(Vec<Listed>, Option<i32>)> {
    let mut reader = PsdReader::new(raw.resource(COMPS)?, None, None);
    let d = read_version_and_descriptor(&mut reader).ok()?;
    let Some(V::List(all)) = d.get("list") else {
        return None;
    };
    let text = |d: &Descriptor, key: &str| match d.get(key) {
        Some(V::Text(t)) => t.trim_end_matches('\0').to_owned(),
        _ => String::new(),
    };
    let own = all.iter().filter_map(|v| match v {
        V::Descriptor(d) => Some(Listed {
            id: number(d, "compID")? as i32,
            name: text(d, "Nm  "),
            comment: text(d, "comment"),
            keeps: number(d, "capturedInfo").unwrap_or(7.0) as i32,
        }),
        _ => None,
    });
    let now = number(&d, "lastAppliedComp").map(|v| v as i32);
    Some((own.collect(), now))
}

/// Layer comps: which layers show and where they lie. What a comp says about
/// layer styles is not kept; each layer has its present style in all of them.
/// `ids` are the layers with their places in the file.
pub fn comps(raw: &Raw, ids: &[(usize, LayerId)], doc: &mut Document) {
    let Some((list, now)) = listed(raw) else {
        return;
    };
    let all: Vec<(LayerId, Vec<Setting>)> = ids
        .iter()
        .filter_map(|&(at, id)| Some((id, settings(raw.layers.get(at)?.block(b"shmd")?))))
        .collect();
    // Where a layer lies in a comp, counted from where it was made.
    let moved = |settings: &[Setting], comp: i32| {
        let mut mine = settings.iter().filter(|s| s.comps.contains(&comp));
        mine.find_map(|s| s.offset).unwrap_or((0, 0))
    };
    for item in list {
        let states = all.iter().filter_map(|(id, settings)| {
            let props = &doc.layer(*id)?.props;
            let mut mine = settings.iter().filter(|s| s.comps.contains(&item.id));
            let visible = mine.find_map(|s| s.visible).unwrap_or(props.visible);
            let (there, here) = (
                moved(settings, item.id),
                now.map_or((0, 0), |now| moved(settings, now)),
            );
            Some(CompState {
                layer: *id,
                visible,
                offset: (
                    props.offset.0 + there.0 - here.0,
                    props.offset.1 + there.1 - here.1,
                ),
                opacity: props.opacity,
                blend: props.blend,
                effects: props.effects.clone(),
                advanced: props.advanced,
            })
        });
        let states: Vec<CompState> = states.collect();
        let id = doc.extras.next_comp;
        doc.extras.next_comp += 1;
        doc.extras.comps.push(LayerComp {
            id,
            name: item.name,
            comment: item.comment,
            visibility: item.keeps & 1 != 0,
            position: item.keeps & 2 != 0,
            appearance: false,
            states,
        });
    }
}
