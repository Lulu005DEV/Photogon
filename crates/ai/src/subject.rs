//! The main subject of a picture, by BiRefNet lite.
//!
//! The file spells out one kind of step in dozens of small ones that move
//! gigabytes about. They are put back together here (`sample`), which gives
//! the same numbers in less time and memory.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use tract_onnx::pb::{ModelProto, NodeProto, OperatorSetIdProto};

use crate::graph::{With, list, node};
use crate::runner::{Block, Runner, load};
use crate::{Error, Map, Picture, Result, sample};

/// The model looks at a square of this many pixels.
const SIDE: usize = 1024;

/// Every spelled-out step lies in a scope with this in its name.
const SCOPE: &str = "/atrous_conv/";

#[derive(Debug)]
pub struct Subject(Runner);

impl Subject {
    pub fn open(path: &Path) -> Result<Self> {
        let mut network = load(path)?;
        rejoin(&mut network)?;
        Runner::new(network, &[&[1, 3, SIDE, SIDE]]).map(Self)
    }

    /// How much each pixel belongs to the subject.
    pub fn find(&self, picture: &Picture) -> Result<Map> {
        let small = picture.resized(SIDE, SIDE);
        // The mean and spread of the pictures it learned from.
        let (mean, spread) = ([0.485, 0.456, 0.406], [0.229, 0.224, 0.225]);
        let input = small.planes(|v, c| (v.clamp(0.0, 1.0) - mean[c]) / spread[c]);
        let out = self.0.run(vec![Block::new(&[1, 3, SIDE, SIDE], input)])?;
        let last = out.last().ok_or(Error::Damaged)?;
        // Some copies of the file end one step earlier.
        let done = last.data.iter().all(|v| (0.0..=1.0).contains(v));
        let share = |v: &f32| if done { *v } else { 1.0 / (1.0 + (-v).exp()) };
        let map = Map {
            w: SIDE,
            h: SIDE,
            data: last.data.iter().map(share).collect(),
        };
        if map.data.len() != SIDE * SIDE {
            return Err(Error::Damaged);
        }
        Ok(map.resized(picture.w, picture.h))
    }
}

/// The scope a node lies in, if it is one of the spelled-out steps.
fn scope(n: &NodeProto) -> Option<&str> {
    n.name.find(SCOPE).map(|i| &n.name[..i + SCOPE.len()])
}

/// Puts the spelled-out steps back together.
fn rejoin(network: &mut ModelProto) -> Result<()> {
    let graph = network.graph.as_mut().ok_or(Error::Damaged)?;
    let old = std::mem::take(&mut graph.node);
    let mut inside: BTreeMap<&str, Vec<&NodeProto>> = BTreeMap::new();
    // Which outputs are read outside the scope they are made in.
    let (mut makers, mut read) = (HashMap::new(), HashSet::new());
    for n in &old {
        let own = scope(n);
        makers.extend(n.output.iter().map(|o| (o.as_str(), n)));
        let from = |i: &String| makers.get(i.as_str()).and_then(|m| scope(m));
        read.extend(
            n.input
                .iter()
                .filter(|i| from(i) != own)
                .map(String::as_str),
        );
        if let Some(s) = own {
            inside.entry(s).or_default().push(n);
        }
    }
    let mut joined = BTreeMap::new();
    for (name, nodes) in &inside {
        let step = join(name, nodes, &makers, &read).ok_or(Error::Damaged)?;
        joined.insert(*name, step);
    }
    for n in &old {
        match scope(n).and_then(|s| joined.get(s)) {
            Some(j) if n.output.first() == j.nodes[1].output.first() => {
                graph.node.extend(j.nodes.iter().cloned());
            }
            Some(j) if !j.kept.contains(&n.name) => {}
            _ => graph.node.push(n.clone()),
        }
    }
    network.opset_import.push(OperatorSetIdProto {
        domain: "photogon".to_owned(),
        version: 1,
    });
    Ok(())
}

/// One step put together again, and which of its old nodes stay.
struct Joined {
    nodes: [NodeProto; 2],
    kept: HashSet<String>,
}

fn join(
    name: &str,
    inside: &[&NodeProto],
    makers: &HashMap<&str, &NodeProto>,
    read: &HashSet<&str>,
) -> Option<Joined> {
    let conv = |part: &str| {
        let mut all = inside.iter().filter(|n| n.op_type == "Conv");
        all.find(|n| n.name.contains(part)).copied()
    };
    let reader = |o: &str| {
        let mut all = inside.iter().filter(|n| n.input.iter().any(|i| i == o));
        all.next().copied()
    };
    let first = |n: &NodeProto| n.output.first().cloned().unwrap_or_default();
    let offsets = conv("offset_conv")?;
    let strength = conv("modulator_conv")?;
    // The strength goes through a curve and is doubled.
    let curve = reader(&first(strength))?;
    let doubled = reader(&first(curve))?;
    let last = inside
        .iter()
        .rev()
        .find(|n| n.op_type == "Conv" && n.name != offsets.name && n.name != strength.name)?;
    let mut outputs = inside.iter().flat_map(|n| &n.output);
    let out = outputs.find(|o| read.contains(o.as_str()))?;
    let side = *list(offsets, "kernel_shape").first()?;
    let pad = *list(offsets, "pads").first()?;
    let mut kept: HashSet<String> = [offsets, strength, curve, doubled]
        .iter()
        .map(|n| n.name.clone())
        .collect();
    let needed = doubled.input.iter().chain(&last.input[1..]);
    kept.extend(
        needed
            .filter_map(|i| makers.get(i.as_str()))
            .map(|n| n.name.clone()),
    );
    let taken = format!("{name}read");
    let points = [
        offsets.input.first()?.as_str(),
        &first(offsets),
        &first(doubled),
    ];
    let mut step = node(sample::NAME, &taken, &points, &taken)
        .int("side", side)
        .int("pad", pad);
    step.domain = "photogon".to_owned();
    let mut input = vec![taken.as_str()];
    input.extend(last.input[1..].iter().map(String::as_str));
    let sum = node("Conv", &format!("{name}sum"), &input, out)
        .ints("kernel_shape", &[side, side])
        .ints("strides", &[side, side])
        .ints("pads", &[0, 0, 0, 0]);
    Some(Joined {
        nodes: [step, sum],
        kept,
    })
}
