//! Display-independent image and lighting inspection. Only this opt-in crate
//! needs file codecs. A game can pass a readback directly to the analyzers.
#![forbid(unsafe_code)]
use anyhow::{Context, Result, ensure};
use image::{ImageReader, Rgb32FImage, RgbImage};
use serde::Serialize;
use std::{fs, path::Path};

pub mod compare;
pub mod gi;
pub mod hdr;
pub mod scene;
pub mod sequence;

pub fn load(path: &Path) -> Result<Rgb32FImage> {
    Ok(decode(path)?.into_rgb32f())
}

/// Require a signal with enough range to support the requested measurement.
/// In particular a regular screenshot cannot stand in for HDR or GI radiance.
pub fn load_signal(path: &Path, encoding: hdr::Encoding) -> Result<Rgb32FImage> {
    use image::ColorType::*;
    let frame = decode(path)?;
    let supported = match encoding {
        hdr::Encoding::Srgb => matches!(frame.color(), Rgb8 | Rgba8 | Rgb16 | Rgba16),
        hdr::Encoding::Pq2020 => matches!(frame.color(), Rgb16 | Rgba16 | Rgb32F | Rgba32F),
        _ => matches!(frame.color(), Rgb32F | Rgba32F),
    };
    ensure!(
        supported,
        "{} contains {:?}, incompatible with {:?}. Use floating-point EXR for linear light, 16-bit RGB PNG or EXR for PQ and RGB PNG for sRGB",
        path.display(),
        frame.color(),
        encoding
    );
    Ok(frame.into_rgb32f())
}

pub fn decode(path: &Path) -> Result<image::DynamicImage> {
    let mut reader = ImageReader::open(path)?.with_guessed_format()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(16_384);
    limits.max_image_height = Some(16_384);
    limits.max_alloc = Some(512 * 1024 * 1024);
    reader.limits(limits);
    let frame = reader
        .decode()
        .with_context(|| format!("decode {}", path.display()))?;
    ensure!(
        u64::from(frame.width()) * u64::from(frame.height()) <= 36_000_000,
        "frame exceeds inspection budget"
    );
    Ok(frame)
}

pub fn json(path: &Path, value: &impl Serialize) -> Result<()> {
    let mut data = serde_json::to_vec_pretty(value)?;
    data.push(b'\n');
    fs::write(path, data)?;
    Ok(())
}

/// Use the nearest-rank definition, including exact sample maxima.
fn percentile(sorted: &[f64], p: f64) -> f64 {
    let rank = (p * sorted.len() as f64).ceil() as usize;
    sorted[rank.saturating_sub(1)]
}
fn byte(x: f64) -> u8 {
    (255. * x.clamp(0., 1.)).round() as u8
}
fn mix(a: [u8; 3], b: [u8; 3], t: f64) -> [u8; 3] {
    std::array::from_fn(|i| {
        (f64::from(a[i]) + (f64::from(b[i]) - f64::from(a[i])) * t.clamp(0., 1.)).round() as u8
    })
}

/// False color with deliberately distinct invalid and over-budget colors.
fn heat(v: f64) -> [u8; 3] {
    const COLORS: [[u8; 3]; 6] = [
        [12, 15, 35],
        [47, 57, 136],
        [14, 152, 175],
        [67, 211, 151],
        [252, 207, 61],
        [248, 75, 36],
    ];
    if !v.is_finite() {
        return [255, 0, 220];
    }
    if v > 1. {
        return [255, 249, 232];
    }
    let a = v.clamp(0., 1.) * 5.;
    let i = (a as usize).min(4);
    mix(COLORS[i], COLORS[i + 1], a - i as f64)
}

fn save_maps(folder: &Path, maps: &[(&str, &RgbImage)]) -> Result<()> {
    fs::create_dir_all(folder)?;
    for &(name, img) in maps {
        img.save(folder.join(format!("{name}.png")))?;
    }
    Ok(())
}
