//! The numbers a histogram panel shows beside the graph.

/// Summary figures of one channel's counts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HistogramStats {
    pub pixels: u64,
    pub mean: f32,
    pub std_dev: f32,
    /// The level where half the pixels are at or below.
    pub median: u8,
}

/// Mean, standard deviation, median and the pixel count of 256 counts.
pub fn histogram_stats(counts: &[u32; 256]) -> HistogramStats {
    let pixels: u64 = counts.iter().map(|&n| u64::from(n)).sum();
    if pixels == 0 {
        return HistogramStats {
            pixels: 0,
            mean: 0.0,
            std_dev: 0.0,
            median: 0,
        };
    }
    let total = pixels as f64;
    let mean = counts
        .iter()
        .enumerate()
        .map(|(v, &n)| v as f64 * f64::from(n))
        .sum::<f64>()
        / total;
    let variance = counts
        .iter()
        .enumerate()
        .map(|(v, &n)| (v as f64 - mean).powi(2) * f64::from(n))
        .sum::<f64>()
        / total;
    let mut seen = 0u64;
    let median = counts
        .iter()
        .position(|&n| {
            seen += u64::from(n);
            seen * 2 >= pixels
        })
        .unwrap_or(0);
    HistogramStats {
        pixels,
        mean: mean as f32,
        std_dev: variance.sqrt() as f32,
        median: median as u8,
    }
}

/// The share of pixels darker than `level`, from 0 to 1.
pub fn percentile(counts: &[u32; 256], level: u8) -> f32 {
    let total: u64 = counts.iter().map(|&n| u64::from(n)).sum();
    if total == 0 {
        return 0.0;
    }
    let below: u64 = counts[..usize::from(level)]
        .iter()
        .map(|&n| u64::from(n))
        .sum();
    (below as f64 / total as f64) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_histogram_is_all_zero() {
        let s = histogram_stats(&[0; 256]);
        assert_eq!((s.pixels, s.median), (0, 0));
        assert_eq!(s.mean, 0.0);
    }

    #[test]
    fn two_levels_give_the_mean_between_them() {
        let mut c = [0u32; 256];
        c[0] = 50;
        c[200] = 50;
        let s = histogram_stats(&c);
        assert_eq!(s.pixels, 100);
        assert!((s.mean - 100.0).abs() < 1e-3);
        assert!((s.std_dev - 100.0).abs() < 1e-3);
        assert_eq!(s.median, 0, "half the pixels are at level 0");
    }

    #[test]
    fn the_median_follows_the_bulk_of_the_pixels() {
        let mut c = [0u32; 256];
        c[10] = 10;
        c[90] = 80;
        c[250] = 10;
        assert_eq!(histogram_stats(&c).median, 90);
    }

    #[test]
    fn percentile_counts_the_pixels_below_a_level() {
        let mut c = [0u32; 256];
        c[10] = 25;
        c[100] = 75;
        assert_eq!(percentile(&c, 10), 0.0);
        assert!((percentile(&c, 11) - 0.25).abs() < 1e-6);
        assert!((percentile(&c, 101) - 1.0).abs() < 1e-6);
        assert_eq!(percentile(&[0; 256], 5), 0.0);
    }
}
