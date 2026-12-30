//! The one step of the subject model that the runner lacks: for each place
//! and each point of a small square, the picture is read at a place moved by
//! an offset and weakened by a mask (a deformable convolution before its
//! last sum).

use rayon::prelude::*;
use tract_onnx::pb::NodeProto;
use tract_onnx::prelude::*;
use tract_onnx::tract_hir::internal::*;

/// The name of the step in a network.
pub const NAME: &str = "PhotogonSample";

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Sample {
    side: usize,
    pad: usize,
}

/// Four places around a point, and how much of each.
type Taps = ([u32; 4], [f32; 4]);

impl Sample {
    /// What each point of each square reads, the same for all channels.
    fn taps(&self, (h, w): (usize, usize), off: &[f32], mask: &[f32]) -> Vec<Taps> {
        let (k, n) = (self.side, h * w);
        let mut taps = vec![Taps::default(); n * k * k];
        taps.par_chunks_mut(w * k)
            .enumerate()
            .for_each(|(row, out)| {
                let (py, ky) = (row / k, row % k);
                for (col, tap) in out.iter_mut().enumerate() {
                    let (px, kx) = (col / k, col % k);
                    let (q, at) = (ky * k + kx, py * w + px);
                    let y = (py + ky) as f32 - self.pad as f32 + off[2 * q * n + at];
                    let x = (px + kx) as f32 - self.pad as f32 + off[(2 * q + 1) * n + at];
                    *tap = around(y, x, h, w, mask[q * n + at]);
                }
            });
        taps
    }
}

fn around(y: f32, x: f32, h: usize, w: usize, much: f32) -> Taps {
    let (top, left) = (y.floor(), x.floor());
    let (fy, fx) = (y - top, x - left);
    let mut tap = Taps::default();
    let corners = [
        (0.0, 0.0, (1.0 - fy) * (1.0 - fx)),
        (0.0, 1.0, (1.0 - fy) * fx),
        (1.0, 0.0, fy * (1.0 - fx)),
        (1.0, 1.0, fy * fx),
    ];
    for (j, (dy, dx, share)) in corners.into_iter().enumerate() {
        let (y, x) = (top + dy, left + dx);
        if y >= 0.0 && x >= 0.0 && y < h as f32 && x < w as f32 {
            tap.0[j] = (y as usize * w + x as usize) as u32;
            tap.1[j] = share * much;
        }
    }
    tap
}

impl Op for Sample {
    fn name(&self) -> StaticName {
        NAME.into()
    }
    op_as_typed_op!();
}

impl EvalOp for Sample {
    op_out_of_plan!();

    fn eval(&self, _: &EvalContext, inputs: TVec<TValue>) -> TractResult<TVec<TValue>> {
        let (x, off, mask) = args_3!(inputs);
        let (c, h, w) = (x.shape()[1], x.shape()[2], x.shape()[3]);
        let (x, off) = (
            x.to_plain_array_view::<f32>()?,
            off.to_plain_array_view::<f32>()?,
        );
        let mask = mask.to_plain_array_view::<f32>()?;
        let plain = || format_err!("the numbers do not lie in order");
        let x = x.as_slice().ok_or_else(plain)?;
        let off = off.as_slice().ok_or_else(plain)?;
        let mask = mask.as_slice().ok_or_else(plain)?;
        let (n, k) = (h * w, self.side);
        ensure!(off.len() == 2 * n * k * k && mask.len() == n * k * k && x.len() == c * n);
        let taps = self.taps((h, w), off, mask);
        let mut out = vec![0.0f32; c * n * k * k];
        out.par_chunks_mut(n * k * k)
            .zip(x.par_chunks(n))
            .for_each(|(out, plane)| {
                for (o, (i, a)) in out.iter_mut().zip(&taps) {
                    *o = (0..4).map(|j| plane[i[j] as usize] * a[j]).sum();
                }
            });
        Ok(tvec!(
            Tensor::from_shape(&[1, c, h * k, w * k], &out)?.into_tvalue()
        ))
    }
}

impl TypedOp for Sample {
    as_op!();

    fn output_facts(&self, inputs: &[&TypedFact]) -> TractResult<TVec<TypedFact>> {
        let s = &inputs[0].shape;
        let (h, w) = (s[2].clone() * self.side, s[3].clone() * self.side);
        Ok(tvec!(f32::fact(&[s[0].clone(), s[1].clone(), h, w])))
    }
}

/// Tells the runner the sizes of what comes out before it runs.
#[derive(Clone, Debug)]
struct Rules(Sample);

impl Expansion for Rules {
    fn name(&self) -> StaticName {
        NAME.into()
    }

    fn rules<'r, 'p: 'r, 's: 'r>(
        &'s self,
        s: &mut Solver<'r>,
        i: &'p [TensorProxy],
        o: &'p [TensorProxy],
    ) -> InferenceResult {
        check_input_arity(i, 3)?;
        check_output_arity(o, 1)?;
        s.equals(&o[0].datum_type, f32::datum_type())?;
        s.equals(&o[0].rank, 4)?;
        s.equals(&o[0].shape[0], &i[0].shape[0])?;
        s.equals(&o[0].shape[1], &i[0].shape[1])?;
        let k = self.0.side;
        s.given(&i[0].shape[2], move |s, h| s.equals(&o[0].shape[2], h * k))?;
        s.given(&i[0].shape[3], move |s, w| s.equals(&o[0].shape[3], w * k))
    }

    fn wire(
        &self,
        name: &str,
        model: &mut TypedModel,
        inputs: &[OutletId],
    ) -> TractResult<TVec<OutletId>> {
        model.wire_node(name, self.0.clone(), inputs)
    }
}

pub fn build(
    _: &tract_onnx::model::ParsingContext,
    node: &NodeProto,
) -> TractResult<(Box<dyn InferenceOp>, Vec<String>)> {
    let step = Sample {
        side: node.get_attr::<usize>("side")?,
        pad: node.get_attr::<usize>("pad")?,
    };
    ensure!(step.side > 0, "a square needs a side");
    Ok((expand(Rules(step)), vec![]))
}
