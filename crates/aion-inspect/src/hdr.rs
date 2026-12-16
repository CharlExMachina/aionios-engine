//! Analyze the selected signal in its declared domain, without inventing
//! display brightness for an SDR screenshot or a scene-linear pass.
use crate::{byte, heat, json, mix, percentile, save_maps};
use aion_color::{self as color, Gamut, Rgb};
use anyhow::{Result, ensure};
use image::{Rgb as Pixel, Rgb32FImage, RgbImage};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Encoding {
    /// sRGB code values in `[0,1]`, such as an SDR screen capture.
    Srgb,
    /// Relative scene-linear values, with no implied display.
    Scene709,
    /// Absolute linear Rec.709 components, in signal cd/m².
    Linear709,
    /// Absolute linear Rec.2020 components, in signal cd/m².
    Linear2020,
    /// Full-range normalized BT.2100 PQ Rec.2020.
    Pq2020,
    /// Extended linear Rec.709, 1.0 = 80 cd/m² by convention.
    Scrgb,
}
impl Encoding {
    pub fn absolute(self) -> bool {
        !matches!(self, Self::Srgb | Self::Scene709)
    }
    pub(crate) fn wide(self) -> bool {
        matches!(self, Self::Pq2020 | Self::Linear2020)
    }
    pub(crate) fn decode(self, code: Rgb) -> Rgb {
        match self {
            Self::Srgb => code.map(color::from_srgb),
            Self::Pq2020 => code.map(color::from_pq),
            Self::Scrgb => code.map(|v| v * 80.),
            _ => code,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub encoding: Encoding,
    pub paper: f64,
    pub peak: f64,
    /// x, y, width, height in source pixels, origin at upper left.
    pub roi: Option<[u32; 4]>,
    pub probes: Vec<[u32; 2]>,
}
impl Config {
    pub fn new(encoding: Encoding) -> Self {
        let (paper, peak) = if encoding.absolute() {
            (203., 1000.)
        } else if encoding == Encoding::Srgb {
            (1., 1.)
        } else {
            (1., 16.)
        };
        Self {
            encoding,
            paper,
            peak,
            roi: None,
            probes: vec![],
        }
    }
}
#[derive(Debug, Serialize)]
pub struct Sample {
    pub xy: [u32; 2],
    pub encoded: Rgb,
    pub linear: Rgb,
    pub luminance: f64,
    pub stops_from_paper: Option<f64>,
}
#[derive(Debug, Serialize)]
pub struct Report {
    pub config: Config,
    pub units: &'static str,
    pub source_size: [u32; 2],
    pub pixels: u64,
    pub invalid: u64,
    pub negative: u64,
    pub mean_y: f64,
    pub min_y: f64,
    pub max_y: f64,
    pub p01: f64,
    pub p50: f64,
    pub p95: f64,
    pub p99: f64,
    pub p999: f64,
    pub brightest: Sample,
    pub max_rgb: f64,
    pub max_rgb_xy: [u32; 2],
    pub above_paper: u64,
    pub above_peak_y: u64,
    pub above_peak_rgb: u64,
    pub above_90_percent_peak_y: u64,
    pub at_ceiling: [u64; 3],
    pub at_ceiling_all: u64,
    pub at_zero_all: u64,
    pub gamut_709_p3_2020_outside: [u64; 4],
    pub histogram_floor_ev: i32,
    pub histogram_bins_per_stop: u32,
    pub histogram: Vec<u64>,
    pub probes: Vec<Sample>,
}
pub struct Analysis {
    pub report: Report,
    pub heatmap: RgbImage,
    pub gamut: RgbImage,
    pub ceiling: RgbImage,
    pub waveform: RgbImage,
    pub parade: RgbImage,
    pub proof: RgbImage,
}
impl Analysis {
    pub fn write(&self, path: &Path) -> Result<()> {
        save_maps(
            path,
            &[
                ("luminance", &self.heatmap),
                ("gamut", &self.gamut),
                ("limits", &self.ceiling),
                ("waveform", &self.waveform),
                ("parade", &self.parade),
                ("proof", &self.proof),
            ],
        )?;
        json(&path.join("metrics.json"), &self.report)
    }
}

const FLOOR: i32 = -12;
const BINS: usize = 96;
const SCOPE_H: u32 = 256;

fn scope(counts: &[[u32; 3]], w: u32, paper: f64, peak: f64) -> RgbImage {
    let paper_row = ((1. - height(paper, paper, peak)) * 255.).round() as u32;
    let peak_row = ((1. - height(peak, paper, peak)) * 255.).round() as u32;
    RgbImage::from_fn(w, SCOPE_H, |x, y| {
        let n = counts[(y * w + x) as usize];
        let base = if y == paper_row {
            [110, 91, 32]
        } else if y == peak_row {
            [125, 47, 32]
        } else if y % 32 == 0 || x % 64 == 0 {
            [30, 38, 57]
        } else {
            [9, 13, 26]
        };
        Pixel(std::array::from_fn(|i| {
            (base[i] as f64 + 95. * (1. + f64::from(n[i])).ln()).min(255.) as u8
        }))
    })
}
fn height(y: f64, paper: f64, peak: f64) -> f64 {
    // Log stops, two stops over the peak, twelve under paper.
    ((y.max(0.) / paper).log2() - f64::from(FLOOR)).max(0.)
        / ((peak / paper).log2() + 2. - f64::from(FLOOR))
}
fn false_color(y: f64, paper: f64, peak: f64) -> [u8; 3] {
    if y < 0. {
        return [130, 35, 210];
    }
    if y > peak {
        return [255, 249, 232];
    }
    if y <= paper {
        return heat(0.6 * (y / paper).sqrt());
    }
    heat(0.6 + 0.4 * (y / paper).ln() / (peak / paper).ln())
}

pub fn analyze(frame: &Rgb32FImage, cfg: Config) -> Result<Analysis> {
    let [left, top, w, h] = cfg.roi.unwrap_or([0, 0, frame.width(), frame.height()]);
    ensure!(
        w > 0
            && h > 0
            && left.checked_add(w).is_some_and(|x| x <= frame.width())
            && top.checked_add(h).is_some_and(|y| y <= frame.height()),
        "invalid region of interest"
    );
    let Config {
        encoding,
        paper,
        peak,
        ..
    } = cfg;
    ensure!(
        paper > 0. && peak >= paper && peak.is_finite() && (peak / paper).is_finite(),
        "require a finite peak >= paper > 0"
    );
    ensure!(
        encoding != Encoding::Srgb || (paper == 1. && peak == 1.),
        "sRGB is relative. Use paper and peak of 1"
    );
    let luma = if encoding.wide() {
        color::y2020
    } else {
        color::y709
    };
    let sample = |[x, y]: [u32; 2]| {
        let encoded = frame.get_pixel(x, y).0.map(f64::from);
        let linear = encoding.decode(encoded);
        let luminance = luma(linear);
        Sample {
            xy: [x, y],
            encoded,
            linear,
            luminance,
            stops_from_paper: (luminance > 0.).then(|| (luminance / paper).log2()),
        }
    };
    let mut probes = Vec::new();
    for &xy in &cfg.probes {
        ensure!(
            xy[0] < frame.width() && xy[1] < frame.height(),
            "probe outside source frame"
        );
        probes.push(sample(xy));
    }
    let pixels = u64::from(w) * u64::from(h);
    ensure!(pixels <= 36_000_000, "region exceeds inspection budget");
    let mut values = Vec::with_capacity(pixels as usize);
    let (
        mut invalid,
        mut negative,
        mut above_paper,
        mut above_peak_y,
        mut above_peak_rgb,
        mut above_90_percent_peak_y,
    ) = (0, 0, 0, 0, 0, 0);
    let mut at_ceiling = [0; 3];
    let (mut at_ceiling_all, mut at_zero_all) = (0, 0);
    let mut gamut_count = [0; 4];
    let mut histogram = vec![0; BINS];
    let (mut sum, mut max_y, mut max_rgb) = (0., f64::NEG_INFINITY, f64::NEG_INFINITY);
    let (mut brightest_xy, mut max_rgb_xy) = ([0, 0], [0, 0]);
    let mut heatmap = RgbImage::new(w, h);
    let mut gamut = RgbImage::new(w, h);
    let mut ceiling = RgbImage::new(w, h);
    let mut proof = RgbImage::new(w, h);
    let sw = w.min(1024);
    let mut wave = vec![[0; 3]; (sw * SCOPE_H) as usize];
    let mut parade = vec![[0; 3]; wave.len() * 3];
    for (x, y, heat_pixel) in heatmap.enumerate_pixels_mut() {
        let xy = [left + x, top + y];
        let code = frame.get_pixel(xy[0], xy[1]).0.map(f64::from);
        let rgb = encoding.decode(code);
        if rgb.iter().any(|v| !v.is_finite())
            || (encoding == Encoding::Srgb && code.iter().any(|v| !(0.0..=1.0).contains(v)))
        {
            invalid += 1;
            let pink = Pixel([255, 0, 220]);
            *heat_pixel = pink;
            gamut.put_pixel(x, y, pink);
            ceiling.put_pixel(x, y, pink);
            proof.put_pixel(x, y, pink);
            continue;
        }
        let lum = luma(rgb);
        values.push(lum);
        sum += lum;
        let high = rgb.into_iter().fold(f64::NEG_INFINITY, f64::max);
        if lum > max_y {
            max_y = lum;
            brightest_xy = xy;
        }
        if high > max_rgb {
            max_rgb = high;
            max_rgb_xy = xy;
        }
        negative += u64::from(rgb.iter().any(|&v| v < 0.));
        above_paper += u64::from(lum > paper);
        above_peak_y += u64::from(lum > peak);
        above_peak_rgb += u64::from(high > peak);
        above_90_percent_peak_y += u64::from(lum > peak * 0.90);
        let limit = rgb.map(|v| v >= peak);
        at_ceiling_all += u64::from(limit.iter().all(|&v| v));
        at_zero_all += u64::from(rgb.iter().all(|&v| v == 0.));
        ceiling.put_pixel(x, y, Pixel(limit.map(|hit| if hit { 255 } else { 0 })));
        let wide = if encoding.wide() {
            rgb
        } else {
            color::rec709_to_2020(rgb)
        };
        let (id, c) = match color::gamut_2020(wide) {
            Gamut::Rec709 => (0, [50, 188, 124]),
            Gamut::DisplayP3 => (1, [64, 144, 255]),
            Gamut::Rec2020 => (2, [251, 154, 39]),
            Gamut::Outside => (3, [244, 44, 67]),
        };
        gamut_count[id] += 1;
        gamut.put_pixel(
            x,
            y,
            Pixel(mix(
                [7, 12, 28],
                c,
                0.32 + 0.68 * (lum.max(0.) / paper).sqrt(),
            )),
        );
        *heat_pixel = Pixel(false_color(lum, paper, peak));
        let rgb709 = if encoding.wide() {
            color::rec2020_to_709(rgb)
        } else {
            rgb
        };
        let denom = if encoding == Encoding::Srgb {
            1.
        } else {
            paper + lum.max(0.)
        };
        proof.put_pixel(x, y, Pixel(rgb709.map(|v| byte(color::to_srgb(v / denom)))));
        let bin = (((lum.max(0.) / paper).log2() - f64::from(FLOOR)) * 4.) as usize;
        histogram[bin.min(BINS - 1)] += 1;
        let column = x * sw / w;
        let row = |v| ((1. - height(v, paper, peak).min(1.)) * 255.).round() as u32;
        let widx = (row(lum) * sw + column) as usize;
        for i in 0..3 {
            at_ceiling[i] += u64::from(limit[i]);
            wave[widx][i] += 1;
            let pidx = (row(rgb[i]) * sw * 3 + column + i as u32 * sw) as usize;
            parade[pidx][i] += 1;
        }
    }
    ensure!(!values.is_empty(), "capture has no finite valid pixels");
    values.sort_unstable_by(f64::total_cmp);
    let report = Report {
        config: cfg,
        units: if encoding.absolute() {
            "signal_cd_m2"
        } else {
            "relative"
        },
        source_size: [frame.width(), frame.height()],
        pixels,
        invalid,
        negative,
        mean_y: sum / (values.len() as f64),
        min_y: values[0],
        max_y,
        p01: percentile(&values, 0.01),
        p50: percentile(&values, 0.5),
        p95: percentile(&values, 0.95),
        p99: percentile(&values, 0.99),
        p999: percentile(&values, 0.999),
        brightest: sample(brightest_xy),
        max_rgb,
        max_rgb_xy,
        above_paper,
        above_peak_y,
        above_peak_rgb,
        above_90_percent_peak_y,
        at_ceiling,
        at_ceiling_all,
        at_zero_all,
        gamut_709_p3_2020_outside: gamut_count,
        histogram_floor_ev: FLOOR,
        histogram_bins_per_stop: 4,
        histogram,
        probes,
    };
    Ok(Analysis {
        report,
        heatmap,
        gamut,
        ceiling,
        proof,
        waveform: scope(&wave, sw, paper, peak),
        parade: scope(&parade, sw * 3, paper, peak),
    })
}
