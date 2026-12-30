//! Small helpers for reading and writing the network descriptions that the
//! runner takes (ONNX).

use std::collections::HashSet;

use tract_onnx::pb::attribute_proto::AttributeType;
use tract_onnx::pb::tensor_proto::DataType;
use tract_onnx::pb::{AttributeProto, GraphProto, NodeProto, TensorProto};

pub fn node(op: &str, name: &str, input: &[&str], output: &str) -> NodeProto {
    NodeProto {
        op_type: op.to_owned(),
        name: name.to_owned(),
        input: input.iter().map(|s| (*s).to_owned()).collect(),
        output: vec![output.to_owned()],
        ..NodeProto::default()
    }
}

/// Settings of a node.
pub trait With: Sized {
    fn with(self, a: AttributeProto) -> Self;
    fn ints(self, name: &str, v: &[i64]) -> Self {
        self.with(AttributeProto {
            name: name.to_owned(),
            r#type: AttributeType::Ints as i32,
            ints: v.to_vec(),
            ..AttributeProto::default()
        })
    }
    fn int(self, name: &str, v: i64) -> Self {
        self.with(AttributeProto {
            name: name.to_owned(),
            r#type: AttributeType::Int as i32,
            i: v,
            ..AttributeProto::default()
        })
    }
    fn float(self, name: &str, v: f32) -> Self {
        self.with(AttributeProto {
            name: name.to_owned(),
            r#type: AttributeType::Float as i32,
            f: v,
            ..AttributeProto::default()
        })
    }
    fn text(self, name: &str, v: &str) -> Self {
        self.with(AttributeProto {
            name: name.to_owned(),
            r#type: AttributeType::String as i32,
            s: v.as_bytes().to_vec(),
            ..AttributeProto::default()
        })
    }
}

impl With for NodeProto {
    fn with(mut self, a: AttributeProto) -> Self {
        self.attribute.push(a);
        self
    }
}

pub fn floats(name: &str, dims: &[usize], v: &[f32]) -> TensorProto {
    TensorProto {
        name: name.to_owned(),
        dims: dims.iter().map(|d| *d as i64).collect(),
        data_type: DataType::Float as i32,
        raw_data: v.iter().flat_map(|x| x.to_le_bytes()).collect(),
        ..TensorProto::default()
    }
}

pub fn whole(name: &str, v: &[i64]) -> TensorProto {
    TensorProto {
        name: name.to_owned(),
        dims: vec![v.len() as i64],
        data_type: DataType::Int64 as i32,
        raw_data: v.iter().flat_map(|x| x.to_le_bytes()).collect(),
        ..TensorProto::default()
    }
}

/// The list of whole numbers a node keeps under `name`.
pub fn list<'a>(n: &'a NodeProto, name: &str) -> &'a [i64] {
    let found = n.attribute.iter().find(|a| a.name == name);
    found.map_or(&[], |a| &a.ints)
}

/// Drops everything that no output needs, unused inputs too. A branch reads
/// names from around it, so what its nodes read counts as well.
pub fn prune(g: &mut GraphProto) {
    let mut needed: HashSet<String> = g.output.iter().map(|o| o.name.clone()).collect();
    let mut stays = vec![false; g.node.len()];
    for (n, stays) in g.node.iter().zip(&mut stays).rev() {
        *stays = n.output.iter().any(|o| needed.contains(o));
        if *stays {
            read_by(n, &mut needed);
        }
    }
    let mut stays = stays.into_iter();
    g.node.retain(|_| stays.next().unwrap_or(true));
    g.input.retain(|i| needed.contains(&i.name));
}

fn read_by(n: &NodeProto, all: &mut HashSet<String>) {
    all.extend(n.input.iter().cloned());
    for inner in n.attribute.iter().filter_map(|a| a.g.as_ref()) {
        inner.node.iter().for_each(|n| read_by(n, all));
        all.extend(inner.output.iter().map(|o| o.name.clone()));
    }
}
