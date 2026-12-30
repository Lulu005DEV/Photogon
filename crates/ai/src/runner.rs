//! Running a network: numbers in, numbers out.

use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::sync::{Arc, Once};

use tract_linalg::multithread::{Executor, set_default_executor};
use tract_onnx::pb::ModelProto;
use tract_onnx::prelude::*;

use crate::{Error, Result, sample};

/// Numbers with the lengths of their sides.
#[derive(Clone, Debug)]
pub struct Block {
    pub dims: Vec<usize>,
    pub data: Vec<f32>,
}

impl Block {
    pub fn new(dims: &[usize], data: Vec<f32>) -> Self {
        Self {
            dims: dims.to_vec(),
            data,
        }
    }
}

pub struct Runner(Arc<TypedRunnableModel>);

/// Every processor core helps with the large sums.
fn all_cores() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| set_default_executor(Executor::RayonGlobal));
}

impl std::fmt::Debug for Runner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Runner")
    }
}

pub fn load(path: &Path) -> Result<ModelProto> {
    let mut file = BufReader::new(File::open(path)?);
    let read = tract_onnx::onnx().proto_model_for_read(&mut file);
    read.map_err(|_| Error::Damaged)
}

impl Runner {
    /// Makes a network ready for inputs of these sizes.
    pub fn new(network: ModelProto, inputs: &[&[usize]]) -> Result<Self> {
        all_cores();
        let ready = || -> TractResult<_> {
            let mut onnx = tract_onnx::onnx();
            onnx.op_register.insert(sample::NAME, sample::build);
            let mut model = onnx.model_for_proto_model(&network)?;
            drop(network);
            for (i, dims) in inputs.iter().enumerate() {
                model = model.with_input_fact(i, f32::fact(*dims).into())?;
            }
            // The full clean-up takes many times longer than it saves later.
            let mut model = model.into_typed()?;
            model.prop_consts()?;
            model.optimize()?;
            model.into_runnable()
        };
        ready().map(Self).map_err(Error::run)
    }

    pub fn run(&self, inputs: Vec<Block>) -> Result<Vec<Block>> {
        let run = || -> TractResult<Vec<Block>> {
            let mut values = tvec!();
            for b in inputs {
                values.push(Tensor::from_shape(&b.dims, &b.data)?.into_tvalue());
            }
            let block = |t: TValue| {
                let all = t.to_plain_array_view::<f32>()?;
                Ok(Block::new(t.shape(), all.iter().copied().collect()))
            };
            self.0.run(values)?.into_iter().map(block).collect()
        };
        run().map_err(Error::run)
    }
}
