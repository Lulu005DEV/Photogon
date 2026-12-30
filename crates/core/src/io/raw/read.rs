//! The part that talks to `rawler`.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

use rawler::decoders::RawDecodeParams;
use rawler::formats::tiff::Rational;
use rawler::imgop::xyz::Illuminant;
use rawler::rawimage::{RawImage, RawImageData, RawPhotometricInterpretation};
use rawler::rawsource::RawSource;
use rawler::{Orientation, RawlerError, get_decoder};

use super::matrix::Mat3;
use super::mosaic::Mosaic;
use super::{Photo, photo, turned};
use crate::io::IoError;

/// The largest sensor read, in pixels.
const MAX_PIXELS: usize = 150_000_000;

fn refuse(why: impl Into<String>) -> IoError {
    IoError::Unsupported(why.into())
}

/// Reads a raw file as light, the right way up.
pub fn read(path: &Path, brighten: bool) -> Result<Photo, IoError> {
    // The decoder may stop with a panic on a file it does not know.
    let (raw, way, exposure) = catch_unwind(AssertUnwindSafe(|| decoded(path)))
        .map_err(|_| refuse("the RAW file could not be read"))?
        .map_err(|e| refuse(format!("this RAW file could not be read ({e})")))?;
    let (mosaic, notes) = mosaic(raw)?;
    let made = catch_unwind(AssertUnwindSafe(|| photo(&mosaic, brighten)));
    let mut made = made.map_err(|_| refuse("the RAW file could not be developed"))?;
    made.notes.splice(0..0, notes);
    made.source = turned(made.source, way);
    made.exposure = exposure;
    Ok(made)
}

/// What the decoder makes of a file, which way up it is meant as EXIF counts,
/// and how much light it was given.
fn decoded(path: &Path) -> Result<(RawImage, u8, Option<f64>), RawlerError> {
    let file = RawSource::new(path)?;
    let (decoder, plain) = (get_decoder(&file)?, RawDecodeParams::default());
    let raw = decoder.raw_image(&file, &plain, false)?;
    let exif = decoder.raw_metadata(&file, &plain).ok().map(|m| m.exif);
    let told = match way(raw.orientation) {
        1 => exif.as_ref().and_then(|e| e.orientation).unwrap_or(1),
        way => u16::from(way),
    };
    let light = exif.and_then(|e| {
        let value = |r: Option<Rational>| {
            let r = r.filter(|r| r.n > 0 && r.d > 0)?;
            Some(f64::from(r.n) / f64::from(r.d))
        };
        let iso = e.iso_speed_ratings.map_or(100.0, f64::from);
        let stop = value(e.fnumber).unwrap_or(1.0);
        Some(value(e.exposure_time)? * iso / 100.0 / (stop * stop))
    });
    Ok((raw, told.min(8) as u8, light))
}

/// What a sensor gives where it can hold no more: the level the file names,
/// or a lower one where many sites stop at the last number that fits in
/// fewer bits.
fn full(raw: &RawImage) -> Option<f32> {
    let RawImageData::Integer(d) = &raw.data else {
        return None;
    };
    let most = *d.iter().max()?;
    let there = d.iter().filter(|v| **v == most).count();
    let last = most > 1000 && (u32::from(most) + 1).is_power_of_two();
    (raw.cpp == 1 && last && there > d.len() / 2000).then_some(f32::from(most))
}

/// Black where the library's list of cameras says 0 and the sensor differs.
fn known_black(raw: &RawImage) -> f32 {
    let late = raw.clean_make == "Samsung" && matches!(&*raw.clean_model, "NX1" | "NX500");
    if late { 128.0 } else { 0.0 }
}

/// The number EXIF gives it.
fn way(o: Orientation) -> u8 {
    match o {
        Orientation::HorizontalFlip => 2,
        Orientation::Rotate180 => 3,
        Orientation::VerticalFlip => 4,
        Orientation::Transpose => 5,
        Orientation::Rotate90 => 6,
        Orientation::Transverse => 7,
        Orientation::Rotate270 => 8,
        Orientation::Normal | Orientation::Unknown => 1,
    }
}

fn matrix(raw: &RawImage) -> Mat3 {
    use Illuminant as I;
    let order = [I::D65, I::D55, I::D75, I::D50, I::Daylight, I::A];
    let found = order.iter().find_map(|i| raw.color_matrix.get(i));
    let found = found.or_else(|| raw.color_matrix.values().next());
    match found.filter(|m| m.len() >= 9) {
        Some(m) => std::array::from_fn(|i| std::array::from_fn(|j| m[i * 3 + j])),
        None => [[0.0; 3]; 3],
    }
}

fn mosaic(raw: RawImage) -> Result<(Mosaic, Vec<String>), IoError> {
    let mut notes = Vec::new();
    if raw.width * raw.height > MAX_PIXELS {
        return Err(refuse(format!(
            "the RAW picture is {}×{}, more than the {} megapixels supported",
            raw.width,
            raw.height,
            MAX_PIXELS / 1_000_000
        )));
    }
    if raw.fuji_rotation_width.is_some() {
        return Err(refuse(
            "sensors with a pattern turned by 45 degrees are not supported",
        ));
    }
    if raw.cpp != 1 && raw.cpp != 3 {
        let n = raw.cpp;
        return Err(refuse(format!(
            "RAW data with {n} values to a pixel is not supported"
        )));
    }
    let count = raw.width * raw.height * raw.cpp;
    let long = match &raw.data {
        RawImageData::Integer(d) => d.len(),
        RawImageData::Float(d) => d.len(),
    };
    if long < count {
        return Err(refuse("the RAW data is incomplete"));
    }
    let (x0, y0, w, h) = match raw.crop_area.or(raw.active_area) {
        Some(r)
            if r.d.w > 0
                && r.d.h > 0
                && r.p.x + r.d.w <= raw.width
                && r.p.y + r.d.h <= raw.height =>
        {
            (r.p.x, r.p.y, r.d.w, r.d.h)
        }
        _ => (0, 0, raw.width, raw.height),
    };
    let mut color: Box<dyn Fn(usize, usize) -> usize + Sync> = Box::new(|_, _| 1);
    let mut size = (1, 1);
    if raw.cpp == 1 {
        match &raw.photometric {
            RawPhotometricInterpretation::Cfa(c) if c.cfa.width > 0 && c.cfa.height > 0 => {
                size = (c.cfa.width, c.cfa.height);
                let cfa = c.cfa.clone();
                // A fourth color is taken for a second green.
                color = Box::new(move |x, y| match cfa.color_at(y, x) {
                    0 => 0,
                    2 => 2,
                    _ => 1,
                });
            }
            _ => notes.push("The sensor saw brightness only, so the picture is gray.".into()),
        }
    }
    let b = &raw.blacklevel;
    let (bw, bh) = (b.width.max(1), b.height.max(1));
    let blacks: Vec<f32> = b.as_vec();
    let least = known_black(&raw);
    // Canon's small raw formats come with black taken off already.
    let halved = raw.cpp == 3 && raw.clean_make == "Canon";
    let black = |x: usize, y: usize, k: usize| {
        let at = ((y % bh) * bw + x % bw) * b.cpp.max(1) + k.min(b.cpp.max(1) - 1);
        let v = blacks.get(at).or(blacks.first()).copied().unwrap_or(0.0);
        if halved { 0.0 } else { v.max(least) }
    };
    let whites = raw.whitelevel.as_vec();
    let full = full(&raw);
    let white = |c: usize| {
        let v = whites.get(c).or(whites.first()).copied().unwrap_or(65535.0);
        let v = full.filter(|f| *f < v).unwrap_or(v);
        if v <= 0.0 { 65535.0 } else { v }
    };
    if (0..3).all(|c| white(c) <= black(x0, y0, 0)) {
        notes.push("The file gives no usable black and white levels; guessed.".into());
    }
    let value = |i: usize| match &raw.data {
        RawImageData::Integer(d) => f32::from(d[i]),
        RawImageData::Float(d) => d[i],
    };
    let mut data = Vec::with_capacity(w * h * raw.cpp);
    for y in y0..y0 + h {
        for x in x0..x0 + w {
            for k in 0..raw.cpp {
                let c = if raw.cpp == 1 { color(x, y) } else { k };
                let low = black(x, y, k);
                let range = (white(c) - low).max(1.0);
                let v = (value((y * raw.width + x) * raw.cpp + k) - low) / range;
                data.push(v.clamp(0.0, 1.0));
            }
        }
    }
    let pattern = (0..size.1).flat_map(|y| (0..size.0).map(move |x| (x, y)));
    let pattern = pattern.map(|(x, y)| color(x0 + x, y0 + y) as u8).collect();
    let mosaic = Mosaic {
        width: w,
        height: h,
        samples: raw.cpp,
        data,
        pattern,
        pattern_width: size.0,
        pattern_height: size.1,
        balance: [raw.wb_coeffs[0], raw.wb_coeffs[1], raw.wb_coeffs[2]],
        xyz_to_cam: matrix(&raw),
    };
    Ok((mosaic, notes))
}
