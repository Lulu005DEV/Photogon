//! Functions of a PDF that say how spot inks look on paper.

use pdf_writer::types::PostScriptOp as P;
use pdf_writer::{Pdf, Ref};

/// Lays inks over cyan, magenta, yellow and black. The amounts of the spot
/// inks come first and those four last. Each spot lets through what lies
/// below, as inks do.
pub fn tint(inks: &[[f32; 4]], process: bool) -> Vec<u8> {
    let mut ops = Vec::new();
    if !process {
        ops.extend([P::Integer(0), P::Integer(0), P::Integer(0), P::Integer(0)]);
    }
    for ink in inks.iter().rev() {
        // The amount goes to the top.
        ops.extend([P::Integer(5), P::Integer(-1), P::Roll]);
        // Black first, as it is the nearest. Each result goes to the bottom,
        // so that after four turns all are in order again.
        for amount in ink.iter().rev() {
            ops.extend([
                P::Dup,
                P::Real(*amount),
                P::Mul,
                P::Integer(1),
                P::Exch,
                P::Sub,
            ]);
            ops.extend([P::Integer(3), P::Integer(-1), P::Roll]);
            ops.extend([P::Integer(1), P::Exch, P::Sub, P::Mul]);
            ops.extend([P::Integer(1), P::Exch, P::Sub]);
            ops.extend([P::Integer(5), P::Integer(1), P::Roll]);
        }
        ops.push(P::Pop);
    }
    P::encode(&ops).to_vec()
}

pub fn function(pdf: &mut Pdf, id: Ref, inputs: usize, code: &[u8]) {
    let mut f = pdf.post_script_function(id, code);
    f.domain([0.0, 1.0].repeat(inputs));
    f.range([0.0, 1.0].repeat(4));
}
