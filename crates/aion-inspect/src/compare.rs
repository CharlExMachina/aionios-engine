//! Compare matching SDR passes. Report coverage separately from color, so a
//! missing object cannot appear accurate just because its background matches.
use crate::{heat, percentile, save_maps};
use aion_color::difference::{delta_e_2000, lab_from_srgb};
use anyhow::{Result, ensure};
use image::{Rgb, RgbImage, RgbaImage};
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Serialize)]
pub struct Report {
    pub dimensions: [u32; 2],
    pub common: u64,
    pub missing: u64,
    pub added: u64,
    pub silhouette_error: f64,
    pub mean_de00: f64,
    pub p50_de00: f64,
    pub p95_de00: f64,
    pub p99_de00: f64,
    pub max_de00: f64,
    pub worst_xy: [u32; 2],
    pub over_2: u64,
    pub coverage_mae: f64,
}
pub struct Comparison {
    pub report: Report,
    pub delta: RgbImage,
    pub coverage: RgbImage,
}
impl Comparison {
    pub fn write(&self, out: &Path) -> Result<()> {
        save_maps(
            out,
            &[("delta-e", &self.delta), ("coverage", &self.coverage)],
        )?;
        crate::json(&out.join("metrics.json"), &self.report)
    }
}

pub fn compare(reference: &RgbaImage, candidate: &RgbaImage) -> Result<Comparison> {
    let (w, h) = reference.dimensions();
    ensure!(
        w > 0 && h > 0 && candidate.dimensions() == (w, h),
        "SDR inputs must have matching dimensions"
    );
    let mut delta = RgbImage::new(w, h);
    let mut coverage = RgbImage::new(w, h);
    let mut errors = Vec::with_capacity(w as usize * h as usize);
    let (mut missing, mut added, mut over_2, mut sum_alpha) = (0, 0, 0, 0_u64);
    let mut sum = 0.;
    let (mut max_de00, mut worst_xy) = (-1., [0, 0]);
    let lab = |[r, g, b, _]: [u8; 4]| lab_from_srgb([r, g, b].map(|k| k as f64 / 255.));
    for (x, y, source) in reference.enumerate_pixels() {
        let test = candidate.get_pixel(x, y);
        sum_alpha += u64::from(source[3].abs_diff(test[3]));
        let color = match (source[3] >= 128, test[3] >= 128) {
            (true, true) => {
                let d = if source.0[..3] == test.0[..3] {
                    0.
                } else {
                    delta_e_2000(lab(source.0), lab(test.0))
                };
                errors.push(d);
                sum += d;
                over_2 += u64::from(d > 2.);
                if d > max_de00 {
                    max_de00 = d;
                    worst_xy = [x, y];
                }
                delta.put_pixel(x, y, Rgb(heat(d / 5.)));
                [49, 62, 91]
            }
            (true, false) => {
                missing += 1;
                [255, 92, 66]
            }
            (false, true) => {
                added += 1;
                [0, 226, 237]
            }
            (false, false) => [6, 10, 24],
        };
        coverage.put_pixel(x, y, Rgb(color));
    }
    ensure!(!errors.is_empty(), "no overlapping visible pixels");
    let common = errors.len() as u64;
    errors.sort_unstable_by(f64::total_cmp);
    Ok(Comparison {
        report: Report {
            dimensions: [w, h],
            common,
            missing,
            added,
            silhouette_error: (missing + added) as f64 / (common + missing + added) as f64,
            mean_de00: sum / common as f64,
            p50_de00: percentile(&errors, 0.50),
            p95_de00: percentile(&errors, 0.95),
            p99_de00: percentile(&errors, 0.99),
            max_de00,
            worst_xy,
            over_2,
            coverage_mae: sum_alpha as f64 / (w as f64 * h as f64 * 255.),
        },
        delta,
        coverage,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;
    #[test]
    fn coverage_and_color_cannot_hide_each_other() {
        let mut a = RgbaImage::from_pixel(3, 1, Rgba([0, 0, 0, 255]));
        let mut b = a.clone();
        a.get_pixel_mut(2, 0)[3] = 0;
        b.get_pixel_mut(1, 0)[3] = 0;
        b.put_pixel(0, 0, Rgba([255; 4]));
        let r = compare(&a, &b).unwrap().report;
        assert_eq!((r.missing, r.added, r.common), (1, 1, 1));
        assert_eq!(r.silhouette_error, 2. / 3.);
        assert!((r.max_de00 - 100.).abs() < 0.001);
        assert_eq!(compare(&a, &a).unwrap().report.max_de00, 0.);
        assert!(compare(&a, &RgbaImage::new(3, 1)).is_err());
    }
}
