//! The sizes in Image Size's Fit To menu.

use photogon_core::doc::MAX_EDGE;

use super::SizeDialog;

/// A box to fit the picture into, long side first, and its resolution.
pub(super) struct Fit {
    pub name: &'static str,
    long: f64,
    short: f64,
    dpi: f32,
}

const fn screen(name: &'static str, long: f64, short: f64, dpi: f32) -> Fit {
    Fit {
        name,
        long,
        short,
        dpi,
    }
}

/// A sheet of paper, in inches, at 300 pixels to the inch.
const fn paper(name: &'static str, long: f64, short: f64) -> Fit {
    Fit {
        name,
        long: long * 300.0,
        short: short * 300.0,
        dpi: 300.0,
    }
}

pub(super) const FITS: [Fit; 12] = [
    screen("960 × 640 px 144 ppi", 960.0, 640.0, 144.0),
    screen("1024 × 768 px 72 ppi", 1024.0, 768.0, 72.0),
    screen("1136 × 640 px 144 ppi", 1136.0, 640.0, 144.0),
    screen("1366 × 768 px 72 ppi", 1366.0, 768.0, 72.0),
    screen("1920 × 1080 px 72 ppi", 1920.0, 1080.0, 72.0),
    screen("3840 × 2160 px 72 ppi", 3840.0, 2160.0, 72.0),
    paper("A3 300 ppi", 16.535, 11.693),
    paper("A4 300 ppi", 11.693, 8.268),
    paper("A5 300 ppi", 8.268, 5.827),
    paper("6 × 4 in 300 ppi", 6.0, 4.0),
    paper("7 × 5 in 300 ppi", 7.0, 5.0),
    paper("11 × 8.5 in 300 ppi", 11.0, 8.5),
];

impl SizeDialog {
    /// The biggest size of the picture's own proportions that fits the box,
    /// turned to suit the picture.
    pub fn fit_to(&mut self, index: usize) {
        let Some(fit) = FITS.get(index) else {
            return;
        };
        let (w, h) = (f64::from(self.original.0), f64::from(self.original.1));
        let (bw, bh) = if w >= h {
            (fit.long, fit.short)
        } else {
            (fit.short, fit.long)
        };
        let scale = (bw / w).min(bh / h);
        let px = |v: f64| (v * scale).round().clamp(1.0, f64::from(MAX_EDGE)) as u32;
        (self.width, self.height) = (px(w), px(h));
        self.dpi = fit.dpi;
        (self.resample, self.keep_shape) = (true, true);
        self.fit = Some(index);
    }

    pub fn original_size(&mut self) {
        (self.width, self.height) = self.original;
        self.dpi = self.original_dpi;
        self.fit = None;
    }
}
