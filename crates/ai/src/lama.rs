//! LaMa's network, written out from its published weights. The file is a
//! zip of numbered lists of numbers, in the order in which the network uses
//! them, so counting is enough to find each.

use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use tract_onnx::pb::tensor_proto::DataType;
use tract_onnx::pb::{GraphProto, ModelProto, NodeProto, OperatorSetIdProto};
use tract_onnx::pb::{TypeProto, ValueInfoProto, type_proto};
use zip::ZipArchive;

use crate::graph::{With, floats, node, whole};
use crate::{Error, Result};

/// Channels that see their surroundings, and channels that see everything.
const NEAR: usize = 128;
pub const FAR: usize = 384;

pub struct Build {
    zip: ZipArchive<BufReader<File>>,
    next: usize,
    names: usize,
    pub graph: GraphProto,
    /// Turning rows into waves and back, as tables (see `waves`).
    pub waves: [String; 6],
}

pub fn network(path: &Path, side: usize) -> Result<ModelProto> {
    let zip = ZipArchive::new(BufReader::new(File::open(path)?));
    let mut b = Build {
        zip: zip.map_err(|_| Error::Damaged)?,
        next: 0,
        names: 0,
        graph: GraphProto::default(),
        waves: Default::default(),
    };
    let kind = type_proto::Tensor {
        elem_type: DataType::Float as i32,
        shape: None,
    };
    let input = |name: &str| ValueInfoProto {
        name: name.to_owned(),
        r#type: Some(TypeProto {
            value: Some(type_proto::Value::TensorType(kind.clone())),
            ..TypeProto::default()
        }),
        ..ValueInfoProto::default()
    };
    b.graph.input = vec![input("image"), input("mask")];
    b.waves = b.waves(side / 8);
    let out = b.all()?;
    b.graph
        .node
        .push(node("Identity", "end", &[&out], "output"));
    b.graph.output = vec![input("output")];
    Ok(ModelProto {
        ir_version: 9,
        opset_import: vec![OperatorSetIdProto {
            domain: String::new(),
            version: 18,
        }],
        graph: Some(b.graph),
        ..ModelProto::default()
    })
}

impl Build {
    pub fn name(&mut self) -> String {
        self.names += 1;
        format!("t{}", self.names)
    }

    /// The next list of numbers in the file.
    pub fn read(&mut self, len: usize) -> Result<Vec<f32>> {
        let name = format!("big-lama/data/{}", self.next);
        self.next += 1;
        let file = self.zip.by_name(&name);
        let mut file = file.map_err(|_| Error::Damaged)?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        if bytes.len() != len * 4 {
            return Err(Error::Damaged);
        }
        let number = |b: &[u8]| f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        Ok(bytes.chunks_exact(4).map(number).collect())
    }

    pub fn table(&mut self, dims: &[usize], v: &[f32]) -> String {
        let name = self.name();
        self.graph.initializer.push(floats(&name, dims, v));
        name
    }

    pub fn op(
        &mut self,
        op: &str,
        input: &[&str],
        more: impl Fn(NodeProto) -> NodeProto,
    ) -> String {
        let name = self.name();
        self.graph.node.push(more(node(op, &name, input, &name)));
        name
    }

    pub fn plain(&mut self, op: &str, input: &[&str]) -> String {
        self.op(op, input, |n| n)
    }

    pub fn conv(&mut self, x: &str, w: Kernel, bias: bool) -> Result<String> {
        let numbers = self.read(w.to * w.from * w.side * w.side)?;
        let weights = self.table(&[w.to, w.from, w.side, w.side], &numbers);
        let mut input = vec![weights];
        if bias {
            let numbers = self.read(w.to)?;
            input.push(self.table(&[w.to], &numbers));
        }
        let x = self.edge(x, (w.side / 2) as i64);
        let mut all = vec![x.as_str()];
        all.extend(input.iter().map(String::as_str));
        let (side, step) = (w.side as i64, w.step);
        Ok(self.op("Conv", &all, |n| {
            n.ints("kernel_shape", &[side; 2])
                .ints("strides", &[step; 2])
        }))
    }

    /// The picture goes on beyond its edges like in a mirror.
    fn edge(&mut self, x: &str, wide: i64) -> String {
        if wide == 0 {
            return x.to_owned();
        }
        let name = self.name();
        let pads = whole(&name, &[0, 0, wide, wide, 0, 0, wide, wide]);
        self.graph.initializer.push(pads);
        self.op("Pad", &[x, &name], |n| n.text("mode", "reflect"))
    }

    /// Evens out `n` channels, taken in the order `order`, and drops what is
    /// below zero.
    pub fn even(&mut self, x: &str, n: usize, order: Option<&[usize]>) -> Result<String> {
        let mut input = vec![x.to_owned()];
        for _ in 0..4 {
            let v = self.read(n)?;
            let v = order.map_or(v.clone(), |o| o.iter().map(|i| v[*i]).collect());
            input.push(self.table(&[n], &v));
        }
        // A count of the pictures it learned from.
        self.next += 1;
        let input: Vec<&str> = input.iter().map(String::as_str).collect();
        let x = self.op("BatchNormalization", &input, |n| n.float("epsilon", 1e-5));
        Ok(self.plain("Relu", &[&x]))
    }

    fn all(&mut self) -> Result<String> {
        let one = self.table(&[1], &[1.0]);
        let known = self.plain("Sub", &[&one, "mask"]);
        let image = self.plain("Mul", &["image", &known]);
        let x = self.op("Concat", &[&image, "mask"], |n| n.int("axis", 1));
        let mut x = self.conv(&x, kernel(4, 64, 7, 1), false)?;
        x = self.even(&x, 64, None)?;
        for n in [64, 128] {
            x = self.conv(&x, kernel(n, n * 2, 3, 2), false)?;
            x = self.even(&x, n * 2, None)?;
        }
        let near = self.conv(&x, kernel(256, NEAR, 3, 2), false)?;
        let far = self.conv(&x, kernel(256, FAR, 3, 2), false)?;
        let mut near = self.even(&near, NEAR, None)?;
        let mut far = self.even(&far, FAR, None)?;
        for _ in 0..18 {
            let (n, f) = self.both(&near, &far)?;
            let (n, f) = self.both(&n, &f)?;
            near = self.plain("Add", &[&near, &n]);
            far = self.plain("Add", &[&far, &f]);
        }
        let mut x = self.op("Concat", &[&near, &far], |n| n.int("axis", 1));
        for n in [512, 256, 128] {
            x = self.grow(&x, n)?;
            x = self.even(&x, n / 2, None)?;
        }
        let x = self.conv(&x, kernel(64, 3, 7, 1), true)?;
        Ok(self.plain("Sigmoid", &[&x]))
    }

    /// Twice as wide and high, half the channels.
    fn grow(&mut self, x: &str, n: usize) -> Result<String> {
        let weights = self.read(n * (n / 2) * 9)?;
        let weights = self.table(&[n, n / 2, 3, 3], &weights);
        let bias = self.read(n / 2)?;
        let bias = self.table(&[n / 2], &bias);
        Ok(self.op("ConvTranspose", &[x, &weights, &bias], |n| {
            n.ints("kernel_shape", &[3, 3])
                .ints("strides", &[2, 2])
                .ints("pads", &[1, 1, 1, 1])
                .ints("output_padding", &[1, 1])
        }))
    }

    /// One layer in which near and far channels tell each other.
    fn both(&mut self, near: &str, far: &str) -> Result<(String, String)> {
        let nn = self.conv(near, kernel(NEAR, NEAR, 3, 1), false)?;
        let nf = self.conv(near, kernel(NEAR, FAR, 3, 1), false)?;
        let fnear = self.conv(far, kernel(FAR, NEAR, 3, 1), false)?;
        let ff = self.everywhere(far)?;
        let n = self.plain("Add", &[&nn, &fnear]);
        let f = self.plain("Add", &[&ff, &nf]);
        Ok((self.even(&n, NEAR, None)?, self.even(&f, FAR, None)?))
    }
}

/// The shape of a set of weights.
pub struct Kernel {
    from: usize,
    to: usize,
    side: usize,
    step: i64,
}

pub fn kernel(from: usize, to: usize, side: usize, step: i64) -> Kernel {
    Kernel {
        from,
        to,
        side,
        step,
    }
}
