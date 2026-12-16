//! Streaming signal measurements. Retain one input and a peak map, never a
//! movie's decoded frame buffers. Y and the largest RGB component differ on
//! saturated colors, so report both with their own frame indices.
use crate::{hdr::Encoding, heat};
use anyhow::{Result, ensure};
use image::{Rgb, Rgb32FImage, RgbImage};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Frame {
    pub id: String,
    pub max_y: f64,
    pub mean_y: f64,
    pub max_rgb: f64,
    pub mean_max_rgb: f64,
    pub brightest_xy: [u32; 2],
    pub max_rgb_xy: [u32; 2],
    pub over_peak: u64,
    pub invalid: u64,
    pub negative: u64,
}
#[derive(Debug, Serialize)]
pub struct Peak {
    pub value: f64,
    pub frame: usize,
}
#[derive(Debug, Serialize)]
pub struct Report {
    pub dimensions: [u32; 2],
    pub encoding: Encoding,
    pub peak: f64,
    pub units: &'static str,
    pub max_y: Peak,
    pub max_average_y: Peak,
    pub largest_mean_y_change: Option<Peak>,
    pub max_rgb: Peak,
    pub max_average_max_rgb: Peak,
    pub over_peak_samples: u64,
    pub invalid: u64,
    pub negative: u64,
    pub frames: Vec<Frame>,
}
pub struct Analyzer {
    encoding: Encoding,
    peak: f64,
    dimensions: Option<(u32, u32)>,
    envelope: Vec<f32>,
    frames: Vec<Frame>,
}
impl Analyzer {
    pub fn new(encoding: Encoding, peak: f64) -> Result<Self> {
        ensure!(
            peak.is_finite() && peak > 0.,
            "expected positive signal peak"
        );
        ensure!(
            encoding != Encoding::Srgb || peak == 1.,
            "sRGB must use relative peak 1"
        );
        Ok(Self {
            encoding,
            peak,
            dimensions: None,
            envelope: vec![],
            frames: vec![],
        })
    }
    pub fn push(&mut self, id: String, image: &Rgb32FImage) -> Result<()> {
        let (w, h) = image.dimensions();
        ensure!(w > 0 && h > 0, "empty frame");
        if let Some(size) = self.dimensions {
            ensure!((w, h) == size, "resolution change within a sequence");
        }
        let encoding = self.encoding;
        let luma = if encoding.wide() {
            aion_color::y2020
        } else {
            aion_color::y709
        };
        let mut f = Frame {
            id,
            max_y: f64::NEG_INFINITY,
            mean_y: 0.,
            max_rgb: f64::NEG_INFINITY,
            mean_max_rgb: 0.,
            brightest_xy: [0, 0],
            max_rgb_xy: [0, 0],
            over_peak: 0,
            invalid: 0,
            negative: 0,
        };
        if self.dimensions.is_none() {
            self.envelope = vec![0.; w as usize * h as usize];
            self.dimensions = Some((w, h));
        }
        for ((x, y, p), cell) in image.enumerate_pixels().zip(&mut self.envelope) {
            let v = p.0.map(f64::from);
            let rgb = encoding.decode(v);
            if !rgb.iter().all(|k| k.is_finite())
                || (encoding == Encoding::Srgb && v.iter().any(|k| !(0.0..=1.).contains(k)))
            {
                f.invalid += 1;
                *cell = f32::NAN;
                continue;
            }
            let component = rgb.into_iter().reduce(f64::max).unwrap();
            let lum = luma(rgb);
            f.mean_y += lum;
            f.mean_max_rgb += component;
            f.over_peak += u64::from(component > self.peak);
            f.negative += u64::from(rgb.iter().any(|&v| v < 0.));
            if component > f.max_rgb {
                f.max_rgb = component;
                f.max_rgb_xy = [x, y];
            }
            if lum > f.max_y {
                f.max_y = lum;
                f.brightest_xy = [x, y];
            }
            if cell.is_finite() {
                *cell = cell.max((component / self.peak) as f32);
            }
        }
        let count = u64::from(w) * u64::from(h) - f.invalid;
        ensure!(count > 0, "no valid samples in frame {}", f.id);
        f.mean_y /= count as f64;
        f.mean_max_rgb /= count as f64;
        self.frames.push(f);
        Ok(())
    }
    pub fn finish(self) -> Result<(Report, RgbImage)> {
        let (w, h) = self
            .dimensions
            .ok_or_else(|| anyhow::anyhow!("supply one or more frames"))?;
        ensure!(!self.frames.is_empty(), "no frames");
        let frames = self.frames;
        let peak = |get: fn(&Frame) -> f64| {
            let mut p = Peak {
                value: get(&frames[0]),
                frame: 0,
            };
            for (i, f) in frames.iter().enumerate().skip(1) {
                let value = get(f);
                if value > p.value {
                    p = Peak { value, frame: i };
                }
            }
            p
        };
        let largest_mean_y_change = frames
            .windows(2)
            .enumerate()
            .map(|(i, w)| Peak {
                value: (w[1].mean_y - w[0].mean_y).abs(),
                frame: i + 1,
            })
            .max_by(|a, b| a.value.total_cmp(&b.value));
        let report = Report {
            dimensions: [w, h],
            encoding: self.encoding,
            peak: self.peak,
            units: if self.encoding.absolute() {
                "signal_cd_m2"
            } else {
                "relative"
            },
            max_y: peak(|f| f.max_y),
            max_average_y: peak(|f| f.mean_y),
            max_rgb: peak(|f| f.max_rgb),
            max_average_max_rgb: peak(|f| f.mean_max_rgb),
            largest_mean_y_change,
            over_peak_samples: frames.iter().map(|f| f.over_peak).sum(),
            invalid: frames.iter().map(|f| f.invalid).sum(),
            negative: frames.iter().map(|f| f.negative).sum(),
            frames,
        };
        let mut map = RgbImage::new(w, h);
        for (px, v) in map.pixels_mut().zip(self.envelope) {
            *px = Rgb(heat(v as f64));
        }
        Ok((report, map))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn peak_pixel_and_frame_average_can_occur_in_different_frames() {
        let mut q = Analyzer::new(Encoding::Linear2020, 1000.).unwrap();
        let mut a = Rgb32FImage::new(2, 1);
        a.put_pixel(1, 0, Rgb([0., 0., 1200.]));
        q.push("blue".into(), &a).unwrap();
        q.push(
            "white".into(),
            &Rgb32FImage::from_pixel(2, 1, Rgb([700.; 3])),
        )
        .unwrap();
        let (r, _) = q.finish().unwrap();
        assert_eq!(r.max_rgb.frame, 0);
        assert_eq!(r.max_rgb.value, 1200.);
        assert_eq!(r.max_average_max_rgb.frame, 1);
        assert_eq!(r.max_average_max_rgb.value, 700.);
        assert_eq!(r.max_y.frame, 1);
        assert_eq!(r.over_peak_samples, 1);
    }
}
