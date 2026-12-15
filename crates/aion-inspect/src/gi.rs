//! Compare matched, scene-linear Rec.709 indirect radiance buffers.
//! Motion comparisons need a reprojected previous image or a locked camera.
use crate::{heat, json, percentile, save_maps};
use aion_color::{Rgb, y709};
use anyhow::{Result, ensure};
use image::{GrayImage, Rgb as Pixel, Rgb32FImage, RgbImage};
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Serialize)]
pub struct Report {
    pub dimensions: [u32; 2],
    pub pixels: u64,
    pub invalid: u64,
    pub negative: u64,
    pub reference_mean_y: f64,
    pub candidate_mean_y: f64,
    pub signed_bias_y: f64,
    pub rgb_rmse: f64,
    pub relative_rmse: Option<f64>,
    pub mean_abs_y: f64,
    pub p95_abs_y: f64,
    pub p99_abs_y: f64,
    pub max_abs_y: f64,
    pub worst_xy: [u32; 2],
    pub guarded_pixels: u64,
    pub max_leak_y: Option<f64>,
    pub leak_xy: Option<[u32; 2]>,
    pub temporal_rmse: Option<f64>,
    pub heat_scale: f64,
}

pub struct Comparison {
    pub report: Report,
    pub difference: RgbImage,
    pub signed: RgbImage,
    pub leaks: RgbImage,
    pub temporal: Option<RgbImage>,
}
impl Comparison {
    pub fn write(&self, out: &Path) -> Result<()> {
        save_maps(
            out,
            &[
                ("error", &self.difference),
                ("bias", &self.signed),
                ("leaks", &self.leaks),
            ],
        )?;
        if let Some(map) = &self.temporal {
            map.save(out.join("temporal.png"))?;
        } else if out.join("temporal.png").exists() {
            std::fs::remove_file(out.join("temporal.png"))?;
        }
        json(&out.join("metrics.json"), &self.report)
    }
}

pub fn compare(
    reference: &Rgb32FImage,
    candidate: &Rgb32FImage,
    mask: Option<&GrayImage>,
    previous: Option<&Rgb32FImage>,
    scale: f64,
) -> Result<Comparison> {
    let (w, h) = reference.dimensions();
    ensure!(
        w > 0 && h > 0 && candidate.dimensions() == (w, h),
        "reference and candidate dimensions must match"
    );
    ensure!(
        mask.is_none_or(|m| m.dimensions() == (w, h)),
        "mask dimensions differ"
    );
    ensure!(
        previous.is_none_or(|p| p.dimensions() == (w, h)),
        "previous frame dimensions differ"
    );
    ensure!(
        scale.is_finite() && scale > 0.,
        "error heat scale must be positive"
    );
    let mut difference = RgbImage::new(w, h);
    let mut signed = RgbImage::new(w, h);
    let mut leaks = RgbImage::new(w, h);
    let mut temporal = previous.map(|_| RgbImage::new(w, h));
    let pixels = u64::from(w) * u64::from(h);
    let mut errors = Vec::with_capacity(pixels as usize);
    let (mut guarded_pixels, mut invalid, mut negative) = (0, 0, 0);
    let (mut re, mut se, mut st, mut sum_ref, mut sum_cur, mut sum_error) =
        (0., 0., 0., 0., 0., 0.);
    let (mut max_abs_y, mut worst_xy) = (-1., [0, 0]);
    let (mut max_leak_y, mut leak_xy) = (None, None);
    let channel_error = |a: Rgb, b: Rgb| (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>();
    for (x, y, px) in reference.enumerate_pixels() {
        let r = px.0.map(f64::from);
        let c = candidate.get_pixel(x, y).0.map(f64::from);
        let p = previous.map_or(c, |im| im.get_pixel(x, y).0.map(f64::from));
        if r.iter().chain(&c).chain(&p).any(|v| !v.is_finite()) {
            invalid += 1;
            for img in [&mut difference, &mut signed, &mut leaks]
                .into_iter()
                .chain(temporal.as_mut())
            {
                img.put_pixel(x, y, Pixel([255, 0, 220]));
            }
            continue;
        }
        negative += u64::from(c.iter().any(|v| *v < 0.));
        let residual = y709(c) - y709(r);
        let abs = residual.abs();
        sum_ref += y709(r);
        sum_cur += y709(c);
        sum_error += abs;
        errors.push(abs);
        let sq = channel_error(r, c);
        re += channel_error(r, [0.; 3]);
        se += sq;
        if abs > max_abs_y {
            max_abs_y = abs;
            worst_xy = [x, y];
        }
        if let Some(t) = temporal.as_mut() {
            let dt = channel_error(p, c);
            st += dt;
            t.put_pixel(x, y, Pixel(heat((dt / 3.).sqrt() / scale)));
        }
        if mask.is_some_and(|m| m.get_pixel(x, y)[0] >= 128) {
            guarded_pixels += 1;
            let leak = residual.max(0.);
            if max_leak_y.is_none_or(|v| leak > v) {
                max_leak_y = Some(leak);
                leak_xy = Some([x, y]);
            }
            leaks.put_pixel(x, y, Pixel(heat(leak / scale)));
        }
        difference.put_pixel(x, y, Pixel(heat((sq / 3.).sqrt() / scale)));
        signed.put_pixel(
            x,
            y,
            Pixel(crate::mix(
                [12, 16, 29],
                if residual > 0. {
                    [255, 120, 34]
                } else {
                    [66, 175, 246]
                },
                abs / scale,
            )),
        );
    }
    ensure!(
        mask.is_none() || guarded_pixels > 0,
        "light-leak guard mask contains no valid active pixels"
    );
    ensure!(!errors.is_empty(), "no valid comparison pixels");
    errors.sort_unstable_by(f64::total_cmp);
    let n = errors.len() as f64;
    let report = Report {
        dimensions: [w, h],
        pixels,
        invalid,
        negative,
        reference_mean_y: sum_ref / n,
        candidate_mean_y: sum_cur / n,
        signed_bias_y: (sum_cur - sum_ref) / n,
        rgb_rmse: (se / (3. * n)).sqrt(),
        relative_rmse: (re > 0.).then(|| (se / re).sqrt()),
        mean_abs_y: sum_error / n,
        p95_abs_y: percentile(&errors, 0.95),
        p99_abs_y: percentile(&errors, 0.99),
        max_abs_y,
        worst_xy,
        guarded_pixels,
        max_leak_y,
        leak_xy,
        temporal_rmse: previous.map(|_| (st / (3. * n)).sqrt()),
        heat_scale: scale,
    };
    Ok(Comparison {
        report,
        difference,
        signed,
        leaks,
        temporal,
    })
}
