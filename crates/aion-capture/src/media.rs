//! The local FFmpeg tools own codecs. We pipe a single frame at a time, with
//! independent progress for the encoder and the game's presentation process.
use crate::{
    Settings,
    process::{Worker, execute, output},
    timeline::{Clock, SAMPLE_RATE, Schedule},
};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::{BufRead, BufReader, Read},
    path::Path,
    process::Command,
};

pub(crate) fn ffmpeg(job: &Path) -> Command {
    let mut cmd = Command::new("ffmpeg");
    cmd.current_dir(job).args([
        "-hide_banner",
        "-loglevel",
        "error",
        "-nostdin",
        "-xerror",
        "-y",
    ]);
    cmd
}
pub(crate) fn probe(job: &Path) -> Command {
    let mut cmd = Command::new("ffprobe");
    cmd.current_dir(job).args(["-v", "error"]);
    cmd
}
pub fn encoder(job: &Path, settings: &Settings, s: &Schedule) -> Result<Worker> {
    if settings.hdr() {
        return crate::hdr::encoder(job, settings, "pictures.tmp.mp4");
    }
    let Clock::Fixed { fps, .. } = s.clock else {
        anyhow::bail!("live frames are encoded by the adapter")
    };
    let dimensions = format!("{}x{}", settings.width, settings.height);
    let mut cmd = ffmpeg(job);
    cmd.args([
        "-f",
        "rawvideo",
        "-pixel_format",
        "rgba",
        "-video_size",
        &dimensions,
        "-framerate",
        &fps.to_string(),
        "-i",
        "pipe:0",
        "-an",
        "-vf",
        "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p,setparams=color_primaries=bt709:color_trc=iec61966-2-1:colorspace=bt709:range=limited",
        "-c:v",
        "libx264",
        "-threads",
        "5",
        "-preset",
        "veryfast",
        "-crf",
        &settings.crf.to_string(),
        "-x264-params",
        "rc-lookahead=8:sync-lookahead=0:bframes=2:ref=2",
        "-color_range",
        "tv",
        "-colorspace",
        "bt709",
        "-color_primaries",
        "bt709",
        "-color_trc",
        "iec61966-2-1",
        "-video_track_timescale",
        &(fps * 1000).to_string(),
        "-fps_mode",
        "passthrough",
        "pictures.tmp.mp4",
    ]);
    Worker::spawn(&mut cmd, job, true, false)
}
pub fn intermediate(s: &Schedule, settings: &Settings) -> &'static str {
    match s.clock {
        Clock::Observed { .. } if settings.hdr() => "pictures.tmp.mp4",
        Clock::Fixed { .. } => "pictures.tmp.mp4",
        Clock::Observed { .. } => "pictures.tmp.mkv",
    }
}
pub fn mux(job: &Path, s: &Schedule, settings: &Settings) -> Result<()> {
    let mut mux = ffmpeg(job);
    let temp = intermediate(s, settings);
    if settings.hdr() {
        let m = crate::hdr::measure::scan(job, temp, settings, s, true)?;
        crate::hdr::tag(&mut mux, settings, &m);
    }
    mux.args(["-i", temp]);
    if s.samples != 0 {
        let size = fs::metadata(job.join("audio.f32"))
            .context("adapter omitted audio.f32")?
            .len();
        ensure!(
            size == 4 * s.samples,
            "PCM length {size} B, expected {} B",
            4 * s.samples
        );
        mux.args([
            "-f",
            "f32le",
            "-ar",
            "48000",
            "-ac",
            "1",
            "-i",
            "audio.f32",
            "-map",
            "0:v",
            "-map",
            "1:a",
            "-c:a",
            "aac",
            "-b:a",
            "160k",
        ]);
    }
    if settings.hdr() {
        mux.args(["-tag:v", "hvc1"]);
    }
    if let Clock::Observed { duration_us } = s.clock {
        mux.args(["-video_track_timescale", "1000000"]);
        if settings.hdr() {
            let timing = crate::hdr::timing(&crate::review::index(job, s)?, duration_us)?;
            if timing.len() > 96000 {
                fs::write(job.join("timing.tmp.txt"), timing)?;
                mux.args(["-/bsf:v", "timing.tmp.txt"]);
            } else {
                mux.args(["-bsf:v", &timing]);
            }
        }
    }
    mux.args([
        "-c:v",
        "copy",
        "-movie_timescale",
        "6000000",
        "-movflags",
        "+faststart",
        "movie.tmp.mp4",
    ]);
    let result = execute(job, &mut mux);
    let _ = fs::remove_file(job.join("timing.tmp.txt"));
    result
}

/// Verify audio after codec priming and discard-only tail padding. Compare
/// actual decoded samples with authored samples at the same time offsets.
fn audio(job: &Path, movie: &str, samples: u64, expected_sound: bool) -> Result<Value> {
    let mut pcm = BufReader::new(File::open(job.join("audio.f32"))?);
    let mut decoder = Worker::spawn(
        ffmpeg(job).args(["-i", movie, "-map", "0:a:0", "-f", "f32le", "pipe:1"]),
        job,
        false,
        true,
    )?;
    let mut decoded = decoder.output.take().unwrap();
    let mut a = [0u8; 16384];
    let mut b = [0u8; 16384];
    let mut remaining = samples;
    let mut ref_energy = 0.;
    let mut energy = 0.;
    let mut cross = 0.;
    let mut peak = 0.0f64;
    while remaining > 0 {
        let n = remaining.min((a.len() / 4) as u64) as usize;
        pcm.read_exact(&mut a[..n * 4])?;
        decoded
            .read_exact(&mut b[..n * 4])
            .context("short decoded audio")?;
        for (left, right) in a[..n * 4]
            .as_chunks::<4>()
            .0
            .iter()
            .zip(b[..n * 4].as_chunks::<4>().0)
        {
            let x = f32::from_le_bytes(*left) as f64;
            let y = f32::from_le_bytes(*right) as f64;
            ensure!(x.is_finite() && y.is_finite(), "nonfinite audio sample");
            peak = peak.max(x.abs());
            ref_energy += x * x;
            energy += y * y;
            cross += x * y;
        }
        remaining -= n as u64;
        decoder.progress();
    }
    let mut pad = Vec::new();
    decoded.take(4097).read_to_end(&mut pad)?;
    ensure!(
        pad.len() < 4096 && pad.len().is_multiple_of(4),
        "unexpected excess AAC samples"
    );
    decoder.finish()?;
    let corr = if ref_energy * energy > 0. {
        cross / (ref_energy * energy).sqrt()
    } else {
        0.
    };
    ensure!(
        !expected_sound || peak > 0.0001,
        "audio was expected but the PCM track is silent"
    );
    if ref_energy > 0.0001 {
        ensure!(
            corr > 0.90,
            "decoded audio does not match source timing (correlation {corr:.3})"
        );
    } else {
        ensure!(energy < 0.001, "unexpected signal in silent track");
    }
    Ok(
        json!({"samples":samples,"rate":SAMPLE_RATE,"correlation":corr,"trailingCodecSamples":pad.len()/4,"sourcePeak":peak}),
    )
}

pub fn verify(
    job: &Path,
    movie: &str,
    settings: &Settings,
    s: &Schedule,
    expected_sound: bool,
) -> Result<Value> {
    let data = output(
        job,
        probe(job).args(["-show_streams", "-of", "json", movie]),
        131072,
    )?;
    let v: Value = serde_json::from_slice(&data)?;
    let streams = v["streams"].as_array().context("no media streams")?;
    ensure!(
        streams.len() == 1 + usize::from(s.samples > 0),
        "incorrect number of streams"
    );
    let video = &streams[0];
    ensure!(
        video["width"] == settings.width && video["height"] == settings.height,
        "encoded video format or dimensions differ from the request"
    );
    let mut light = Value::Null;
    if settings.hdr() {
        crate::hdr::check(video)?;
        let stats = crate::hdr::validate_stats(job, settings, video)?;
        if movie == "movie.mp4" {
            let decoded = crate::hdr::measure::scan(job, movie, settings, s, false)?;
            ensure!(
                decoded == stats,
                "decoded HDR frames differ from luminance analysis"
            );
        }
        light = json!(stats);
    } else {
        ensure!(
            video["codec_name"] == "h264"
                && video["pix_fmt"] == "yuv420p"
                && video["color_space"] == "bt709"
                && video["color_primaries"] == "bt709"
                && video["color_transfer"] == "iec61966-2-1"
                && video["color_range"] == "tv",
            "unexpected SDR transform"
        );
    }
    let scale = video["time_base"]
        .as_str()
        .and_then(|t| t.strip_prefix("1/"))
        .context("unexpected time_base")?
        .parse::<u64>()?;
    let frames = crate::review::index(job, s)?;
    let (stride, duration) = match s.clock {
        Clock::Fixed { fps, .. } => {
            ensure!(
                scale > 0 && scale.is_multiple_of(fps),
                "video time base cannot express exact frames"
            );
            (scale / fps, s.frames * (scale / fps))
        }
        Clock::Observed { duration_us } => {
            ensure!(scale == 1000000, "expected observed microsecond clock");
            (1, duration_us)
        }
    };
    ensure!(
        video["duration_ts"] == duration,
        "wrong video duration {} expected {}",
        video["duration_ts"],
        duration
    );
    // Decode in display order. Container frame counts alone miss corrupt data,
    // duplicated timestamps and reordered pictures.
    let mut probe_frames = Worker::spawn(
        probe(job).args([
            "-threads",
            "4",
            "-select_streams",
            "v:0",
            "-show_frames",
            "-show_entries",
            "frame=pts",
            "-of",
            "default=nw=1:nk=0",
            movie,
        ]),
        job,
        false,
        true,
    )?;
    let mut count = 0;
    for line in BufReader::new(probe_frames.output.take().unwrap()).lines() {
        if let Some(value) = line?.strip_prefix("pts=") {
            ensure!(
                count < s.frames && value.parse::<u64>()? == frames[count as usize].pts * stride,
                "invalid presentation timestamp on frame {count}"
            );
            count += 1;
            probe_frames.progress();
        }
    }
    probe_frames.finish()?;
    ensure!(count == s.frames, "decoded {count} of {} frames", s.frames);
    let audio = if s.samples > 0 {
        let a = &streams[1];
        ensure!(
            a["codec_name"] == "aac"
                && a["sample_rate"] == "48000"
                && a["channels"] == 1
                && a["start_pts"] == 0
                && a["time_base"] == "1/48000"
                && a["duration_ts"] == s.samples,
            "unexpected audio duration, priming or format ({})",
            a["duration_ts"]
        );
        audio(job, movie, s.samples, expected_sound)?
    } else {
        Value::Null
    };
    Ok(
        json!({"decoded":count,"videoTimeBase":scale,"ptsUnit":stride,"color":if settings.hdr() {"PQ HDR / BT.2020 limited"} else {"sRGB SDR / BT.709 limited"},"luminance":light,"audio":audio}),
    )
}
pub fn still(job: &Path, movie: &str, index: u64, path: &str, settings: &Settings) -> Result<()> {
    if settings.hdr() {
        return crate::hdr::measure::still(job, movie, index, path, settings);
    }
    execute(
        job,
        ffmpeg(job).args([
            "-i",
            movie,
            "-vf",
            &format!("select=eq(n\\,{index})"),
            "-frames:v",
            "1",
            "-an",
            path,
        ]),
    )?;
    ensure!(fs::metadata(job.join(path))?.len() > 0, "empty picture");
    Ok(())
}
