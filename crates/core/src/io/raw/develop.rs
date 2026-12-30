//! From the sensor's values to light that can be developed: white balance,
//! three colors for every pixel, highlights that come back, the camera's
//! color matrix, and how much brighter the picture should be.

use rayon::prelude::*;

use super::demosaic::planes;
use super::mosaic::Mosaic;
use super::recover::Ratios;
use crate::develop::{Source, times};

pub struct Photo {
    pub source: Source,
    pub notes: Vec<String>,
    /// How much light it was given, as `meta::exposure` counts it.
    pub exposure: Option<f64>,
}

/// `brighten`: the brightest tones nearly reach white.
pub fn photo(m: &Mosaic, brighten: bool) -> Photo {
    let look = m.look();
    let (w, h) = (m.width, m.height);
    let ratios = Ratios::new(m, look.balance);
    let colors = (m.samples == 1).then(|| planes(m, look.balance));
    let mut px = vec![[0u16; 4]; w * h];
    px.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        for (x, out) in row.iter_mut().enumerate() {
            let i = y * w + x;
            let mut c = match &colors {
                Some(p) => [p.green[i] + p.red[i], p.green[i], p.green[i] + p.blue[i]],
                None => std::array::from_fn(|k| m.data[i * 3 + k] * look.balance[k]),
            };
            if let Some(r) = &ratios {
                c = r.mend(c, look.balance, x, y);
            }
            *out = Source::pack(times(&look.to_work, c).map(|v| v.max(0.0)));
        }
    });
    drop(colors);
    let mut source = Source::new(w, h, px);
    source.as_shot = Some(look.shot);
    if brighten {
        source.gain = exposure(&source);
    }
    Photo {
        source,
        notes: look.notes,
        exposure: None,
    }
}

/// How much to multiply the light by so that the brightest 0.1% of pixels just
/// reach white: at least 1 and at most 8.
fn exposure(s: &Source) -> f32 {
    let mut histogram = vec![0u64; 4096];
    let (w, h) = s.size();
    let level = &s.levels[0];
    for y in (0..h).step_by(2) {
        for x in (0..w).step_by(2) {
            let p = level.get(x as i64, y as i64);
            let top = p[0].max(p[1]).max(p[2]).min(1.0);
            histogram[(top * 4095.0) as usize] += 1;
        }
    }
    let allowed = histogram.iter().sum::<u64>() / 1000;
    let mut above = 0;
    for (bin, count) in histogram.iter().enumerate().rev() {
        above += count;
        if above > allowed {
            return (0.98 * 4096.0 / (bin + 1) as f32).clamp(1.0, 8.0);
        }
    }
    1.0
}
