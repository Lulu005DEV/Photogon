//! Works around what `ag-psd` 0.3.0 cannot read.

use std::borrow::Cow;

/// The file as `ag-psd` 0.3.0 can read all of it.
///
/// It turns away CMYK, Lab, duotone and multichannel files because of their
/// pixels, which Photogon reads itself, so the file is said to be RGB. And it
/// reads a vector mask only under the key `vsms`: its alias table sends
/// `vmsk`, the usual key in a PSD, to `vsms`, which has no handler. The two
/// blocks are laid out alike, so the key is renamed. Last, it gives up on
/// layers of less than no size, and on mask records whose parameters it
/// takes for another mask; Photogon reads places and masks itself.
pub fn readable(file: &[u8]) -> Cow<'_, [u8]> {
    const MODE: usize = 24;
    let mut out = Cow::Borrowed(file);
    if file.get(MODE..MODE + 2).is_some_and(|m| m != [0, 3]) {
        out.to_mut()[MODE..MODE + 2].copy_from_slice(&[0, 3]);
    }
    let mut at = 0;
    while let Some(found) = file[at..].iter().position(|&b| b == b'8') {
        let start = at + found;
        if file.get(start..start + 8) == Some(b"8BIMvmsk") {
            out.to_mut()[start + 4..start + 8].copy_from_slice(b"vsms");
        }
        at = start + 1;
    }
    let Some(raw) = super::raw::parse(file) else {
        return out;
    };
    let place = |part: &[u8]| (part.as_ptr() as usize).checked_sub(file.as_ptr() as usize);
    for layer in &raw.layers {
        let [top, left, bottom, right] = layer.rect;
        if (bottom < top || right < left)
            && let Some(at) = place(layer.record)
        {
            let corner: Vec<u8> = layer.record[..8].to_vec();
            out.to_mut()[at + 8..at + 16].copy_from_slice(&corner);
        }
        if let Some(at) = place(layer.mask_part).filter(|_| !layer.mask_part.is_empty()) {
            out.to_mut()[at..at + layer.mask_part.len()].fill(0);
        }
    }
    out
}
