//! Streaming, bounded-memory inspection of decoded Main 10 pictures.
//! CLL/FALL use maxRGB. The false-color image uses photometric BT.2020 Y.
use crate::{
    Settings,
    media::ffmpeg,
    process::{Worker, output},
    project::write_json,
    timeline::Schedule,
};
use aion_color::{
    from_pq, rec2020_to_709, to_srgb,
    video::{MASTER_PEAK, REFERENCE_WHITE},
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::{BufWriter, Read},
    path::Path,
};

#[derive(Default, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub max_cll: u32,
    pub max_fall: u32,
    pub peak_y_nits: f64,
    pub peak_frame: u64,
    pub peak_xy: [u32; 2],
    pub brightest_average_frame: u64,
    pub frames: u64,
    pub pixels: u64,
    pub above_white: u64,
    pub above_master: u64,
    pub max_rgb_above_master: u64,
    pub histogram_y: [u64; 8],
    pub bounds_nits: [u32; 7],
    pub colors: [String; 8],
    pub decoded_blake3: String,
}
const BOUNDS: [u32; 7] = [1, 50, 100, 203, 400, 600, 1000];
const COLORS: [[u8; 3]; 8] = [
    [11, 12, 27],
    [46, 60, 108],
    [71, 123, 185],
    [100, 204, 218],
    [106, 222, 141],
    [255, 208, 79],
    [255, 122, 55],
    [247, 35, 93],
];
fn band(y: f32) -> usize {
    if y > 203. {
        if y > 600. {
            6 + usize::from(y > 1000.)
        } else {
            4 + usize::from(y > 400.)
        }
    } else if y > 50. {
        2 + usize::from(y > 100.)
    } else {
        usize::from(y > 1.)
    }
}
const LUT: usize = 65536;
fn table() -> Vec<f32> {
    (0..=LUT)
        .map(|i| from_pq(i as f64 / LUT as f64) as f32)
        .collect()
}
fn word(data: &[u8], i: usize) -> f32 {
    u16::from_le_bytes([data[i * 2], data[i * 2 + 1]]) as f32
}
/// Process 2x2 blocks so the centered chroma pair and its contributions
/// are read once. No conversion to an eight-bit intermediate.
fn visit(
    bytes: &[u8],
    s: &Settings,
    lut: &[f32],
    rows: std::ops::Range<usize>,
    mut pixel: impl FnMut(usize, [f32; 3]),
) {
    let w = s.width as usize;
    let h = s.height as usize;
    let n = w * h;
    let eotf = |x: f32| lut[((x * LUT as f32 + 0.5) as usize).min(LUT)];
    for row in rows {
        for col in 0..w / 2 {
            let p = 2 * (row * w + col);
            let q = n + row * w / 2 + col;
            let db = (word(bytes, q) - 512.) * (0.9407 / 448.);
            let dr = (word(bytes, q + n / 4) - 512.) * (0.7373 / 448.);
            let dg = -(0.2627 * dr + 0.0593 * db) / 0.678;
            for k in [p, p + 1, p + w, p + w + 1] {
                let y = (word(bytes, k) - 64.) / 876.;
                pixel(k, [eotf(y + dr), eotf(y + dg), eotf(y + db)]);
            }
        }
    }
}
#[derive(Default, Debug, PartialEq)]
struct Light {
    histogram: [u64; 8],
    peak: f32,
    pos: usize,
    max: f32,
    total: f64,
    over: u64,
}

// Split only the scan, without making another copy of a 4K frame. Fixed
// bands and reduction order also keep ties and sums independent of worker
// count. Small captures run entirely on the calling thread.
fn analyze(bytes: &[u8], s: &Settings, lut: &[f32], workers: usize) -> Light {
    let rows = s.height as usize / 2;
    let n = if s.width * s.height < 500_000 { 1 } else { 8 };
    let mut parts: [Light; 8] = Default::default();
    let scan = |offset: usize, parts: &mut [Light]| {
        for (j, part) in parts.iter_mut().enumerate() {
            let i = offset + j;
            visit(bytes, s, lut, i * rows / n..(i + 1) * rows / n, |k, rgb| {
                let v = y(rgb);
                let highest = rgb[0].max(rgb[1]).max(rgb[2]);
                part.max = part.max.max(highest);
                part.total += f64::from(highest);
                part.over += u64::from(highest > MASTER_PEAK as f32);
                part.histogram[band(v)] += 1;
                if v > part.peak {
                    part.peak = v;
                    part.pos = k;
                }
            });
        }
    };
    if n == 1 || workers < 2 {
        scan(0, &mut parts[..n]);
    } else {
        std::thread::scope(|scope| {
            let width = n.div_ceil(workers);
            let (first, rest) = parts[..n].split_at_mut(width);
            for (i, group) in rest.chunks_mut(width).enumerate() {
                scope.spawn(move || scan((i + 1) * width, group));
            }
            scan(0, first);
        });
    }
    let mut light = Light::default();
    for part in &parts[..n] {
        if part.peak > light.peak {
            light.peak = part.peak;
            light.pos = part.pos;
        }
        light.max = light.max.max(part.max);
        light.total += part.total;
        light.over += part.over;
        for (to, from) in light.histogram.iter_mut().zip(part.histogram) {
            *to += from;
        }
    }
    light
}

fn y([r, g, b]: [f32; 3]) -> f32 {
    0.2627 * r + 0.678 * g + 0.0593 * b
}
fn png(path: &Path, s: &Settings, pixels: &[u8]) -> Result<()> {
    let mut enc = png::Encoder::new(BufWriter::new(File::create(path)?), s.width, s.height);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    let mut out = enc.write_header()?;
    out.write_image_data(pixels)?;
    out.finish()?;
    Ok(())
}
pub fn scan(
    job: &Path,
    movie: &str,
    s: &Settings,
    schedule: &Schedule,
    save: bool,
) -> Result<Stats> {
    let mut cmd = ffmpeg(job);
    cmd.args([
        "-threads",
        "3",
        "-i",
        movie,
        "-an",
        "-pix_fmt",
        "yuv420p10le",
        "-fps_mode",
        "passthrough",
        "-threads:v",
        "1",
    ]);
    // A queue of eight raw 4K frames alone costs ~190 MiB. FFmpeg 5 only
    // accepts thread_queue_size on input. Older and unknown builds keep
    // their own queue policy. Probe the local decoder even on archived jobs.
    if s.width * s.height >= 1_000_000 {
        let version = output(job, ffmpeg(job).arg("-version"), 65536)?;
        if String::from_utf8_lossy(&version)
            .split_whitespace()
            .nth(2)
            .and_then(|v| {
                v.trim_start_matches('n')
                    .split('.')
                    .next()?
                    .parse::<u32>()
                    .ok()
            })
            .is_some_and(|major| major >= 6)
        {
            cmd.args(["-thread_queue_size", "1"]);
        }
    }
    let mut worker = Worker::spawn(cmd.args(["-f", "rawvideo", "pipe:1"]), job, false, true)?;
    let mut source = worker.output.take().unwrap();
    let mut bytes = vec![0; s.frame_bytes()];
    let mut peak = Vec::new();
    let mut digest = blake3::Hasher::new();
    let lut = table();
    let mut stat = Stats {
        frames: schedule.frames,
        pixels: u64::from(s.width * s.height) * schedule.frames,
        bounds_nits: BOUNDS,
        colors: COLORS.map(|[r, g, b]| format!("#{r:02x}{g:02x}{b:02x}")),
        ..Default::default()
    };
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get().min(4));
    let mut max_rgb = 0f32;
    let mut fall = 0f64;
    for i in 0..schedule.frames {
        source.read_exact(&mut bytes)?;
        digest.update(&bytes);
        let light = analyze(&bytes, s, &lut, workers);
        max_rgb = max_rgb.max(light.max);
        stat.max_rgb_above_master += light.over;
        for (to, from) in stat.histogram_y.iter_mut().zip(light.histogram) {
            *to += from;
        }
        let top = light.peak;
        let pos = light.pos;
        if i == 0 || f64::from(top) > stat.peak_y_nits {
            stat.peak_frame = i;
            stat.peak_y_nits = f64::from(top);
            stat.peak_xy = [pos as u32 % s.width, pos as u32 / s.width];
            if save {
                peak.clone_from(&bytes);
            }
        }
        let average = light.total / f64::from(s.width * s.height);
        if average > fall {
            fall = average;
            stat.brightest_average_frame = i;
        }
        worker.progress();
    }
    ensure!(source.read(&mut [0u8; 1])? == 0, "extra decoded HDR data");
    worker.finish()?;
    stat.max_cll = max_rgb.ceil() as u32;
    stat.max_fall = fall.ceil() as u32;
    stat.peak_y_nits = (stat.peak_y_nits * 100.).round() / 100.;
    stat.above_white = stat.histogram_y[4..].iter().sum();
    stat.above_master = stat.histogram_y[7];
    stat.decoded_blake3 = digest.finalize().to_hex().to_string();
    if save {
        let mut map = vec![0; s.frame_bytes()];
        visit(&peak, s, &lut, 0..s.height as usize / 2, |k, rgb| {
            map[3 * k..3 * k + 3].copy_from_slice(&COLORS[band(y(rgb))])
        });
        png(&job.join("heatmap.png"), s, &map)?;
        write_json(&job.join("luminance.json"), &stat)?;
    }
    Ok(stat)
}

/// Review PNGs must be usable on an ordinary display. Compress the upper
/// quarter with one scalar, preserving chromaticity. The movie stays PQ.
pub fn still(job: &Path, movie: &str, index: u64, path: &str, s: &Settings) -> Result<()> {
    let mut decoder = Worker::spawn(
        ffmpeg(job).args([
            "-threads",
            "3",
            "-i",
            movie,
            "-vf",
            &format!("select=eq(n\\,{index})"),
            "-frames:v",
            "1",
            "-an",
            "-pix_fmt",
            "yuv420p10le",
            "-threads:v",
            "1",
            "-f",
            "rawvideo",
            "pipe:1",
        ]),
        job,
        false,
        true,
    )?;
    let mut bytes = vec![0; s.frame_bytes()];
    decoder.output.take().unwrap().read_exact(&mut bytes)?;
    decoder.finish()?;
    let mut pixels = vec![0; bytes.len()];
    visit(&bytes, s, &table(), 0..s.height as usize / 2, |k, rgb| {
        let linear = rec2020_to_709(rgb.map(|v| f64::from(v) / REFERENCE_WHITE));
        let max = linear.into_iter().fold(0.75, f64::max);
        let scale = (1. - 0.0625 / (max - 0.5)) / max;
        let pixel = linear.map(|c| (255. * to_srgb((c * scale).clamp(0., 1.))).round() as u8);
        pixels[k * 3..k * 3 + 3].copy_from_slice(&pixel);
    });
    png(&job.join(path), s, &pixels)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn worker_count_preserves_all_bands_and_ties() {
        let s: Settings = serde_json::from_value(serde_json::json!({
            "width": 1024, "height": 514, "fps": 60, "scene": "ramp", "quality": "high",
            "profile": "draft", "fit": "pad", "mode": "offline", "crf": 21
        }))
        .unwrap();
        let mut data = vec![0u8; s.width as usize * s.height as usize * 3];
        for (i, pair) in data.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            let code = if i < (s.width * s.height) as usize {
                (64 + i % 877) as u16
            } else {
                512
            };
            pair.copy_from_slice(&code.to_le_bytes());
        }
        let lut = table();
        let reference = analyze(&data, &s, &lut, 1);
        assert_eq!(
            reference.histogram.iter().sum::<u64>(),
            u64::from(s.width * s.height)
        );
        assert_eq!(reference.peak, 10000.);
        // In 2x2 chroma-block order row 1, column 729 precedes row 0, column 876.
        assert_eq!(reference.pos, 1024 + 729);
        assert!(reference.histogram.into_iter().all(|n| n > 0));
        for workers in [2, 3, 4, 8] {
            assert_eq!(reference, analyze(&data, &s, &lut, workers));
        }
    }

    #[test]
    fn legend_matches_histogram() {
        for (i, limit) in BOUNDS.into_iter().enumerate() {
            assert_eq!(band(limit as f32), i);
            assert_eq!(band(limit as f32 + 0.01), i + 1);
        }
    }
}
