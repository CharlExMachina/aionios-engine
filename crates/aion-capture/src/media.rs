pub mod inspect;
use crate::{
    Settings,
    hdr::measure::{Pass, Plane, Stats, scan},
    process::{Worker, Workers},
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
fn track_scale(s: &Schedule) -> Result<u64> {
    match s.clock {
        Clock::Observed { .. } => Ok(1_000_000),
        Clock::Fixed {
            fps,
            duration: [_, d],
        } => {
            let scale = fps.numerator() / crate::timeline::gcd(fps.numerator(), d) * d;
            ensure!(
                i32::try_from(scale).is_ok(),
                "MP4 time base cannot express this duration and frame rate"
            );
            Ok(scale * 1000u64.min(i32::MAX as u64 / scale))
        }
    }
}

pub fn encoder<'w>(
    w: &'w Workers,
    job: &Path,
    settings: &Settings,
    s: &Schedule,
) -> Result<Worker<'w>> {
    if settings.hdr() {
        return crate::hdr::encoder(w, job, settings, "pictures.tmp.mp4", track_scale(s)?);
    }
    let fps = settings.fps.unwrap_or(crate::timeline::Rate::new(60, 1)?);
    let scale = track_scale(s)?;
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
        "rc-lookahead=8:sync-lookahead=0:bframes=0:ref=2",
        "-color_range",
        "tv",
        "-colorspace",
        "bt709",
        "-color_primaries",
        "bt709",
        "-color_trc",
        "iec61966-2-1",
        "-video_track_timescale",
        &scale.to_string(),
        "-fps_mode",
        "passthrough",
        "pictures.tmp.mp4",
    ]);
    w.spawn(&mut cmd, true, false)
}
pub const INTERMEDIATE: &str = "pictures.tmp.mp4";
pub fn mux(w: &Workers, job: &Path, s: &Schedule, settings: &Settings) -> Result<()> {
    let mut mux = ffmpeg(job);
    let temp = INTERMEDIATE;
    let mut light = None;
    if settings.hdr() {
        let m = scan(w, job, temp, &Plane::from(settings), s.frames, Pass::Master)?;
        light = Some(m);
    }
    mux.args(["-i", temp]);
    if s.samples != 0 {
        let size = fs::metadata(job.join("audio.f32"))
            .context("player omitted audio.f32")?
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
    if let Clock::Fixed {
        fps,
        duration: [n, d],
    } = s.clock
        && s.rounded_up
    {
        let scale = track_scale(s)?;
        let step = scale / fps.numerator() * fps.denominator();
        let tail = n * (scale / d) - (s.frames - 1) * step;
        let timing = format!("setts=duration={tail}");
        mux.args([
            "-video_track_timescale",
            &scale.to_string(),
            "-bsf:v",
            &timing,
        ]);
    } else if let Clock::Observed { duration_us } = s.clock {
        mux.args(["-video_track_timescale", "1000000"]);
        {
            let timing = crate::hdr::timing(&crate::review::index(job, s)?, duration_us)?;
            if timing.len() > 96000 {
                fs::write(job.join("timing.tmp.txt"), timing)?;
                mux.args(["-/bsf:v", "timing.tmp.txt"]);
            } else {
                mux.args(["-bsf:v", &timing]);
            }
        }
    }
    if !s.rounded_up && matches!(s.clock, Clock::Fixed { .. }) {
        mux.args(["-video_track_timescale", &track_scale(s)?.to_string()]);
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
    let result = w.execute(&mut mux);
    let _ = fs::remove_file(job.join("timing.tmp.txt"));
    result?;
    if let Some(light) = light {
        crate::hdr::metadata::stamp(&job.join("movie.tmp.mp4"), light.max_cll, light.max_fall)?;
    }
    Ok(())
}

fn audio(
    w: &Workers,
    job: &Path,
    movie: &str,
    samples: u64,
    expected_sound: bool,
) -> Result<Value> {
    let mut pcm = BufReader::new(File::open(job.join("audio.f32"))?);
    let mut decoder = w.spawn(
        ffmpeg(job).args(["-i", movie, "-map", "0:a:0", "-f", "f32le", "pipe:1"]),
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
    let mut decoded_peak = 0.0f64;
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
            decoded_peak = decoded_peak.max(y.abs());
            ref_energy += x * x;
            energy += y * y;
            cross += x * y;
        }
        remaining -= n as u64;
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
    let floor = f64::from(crate::protocol::AUDIO_SIGNAL_FLOOR);
    let has_signal = decoded_peak > floor;
    ensure!(
        !expected_sound || (peak > floor && has_signal),
        "audio was expected but the source or decoded track is silent"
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
        json!({"samples":samples,"rate":SAMPLE_RATE,"correlation":corr,"trailingCodecSamples":pad.len()/4,"sourcePeak":peak,"decodedPeak":decoded_peak,"hasSignal":has_signal}),
    )
}

pub fn verify(
    w: &Workers,
    job: &Path,
    movie: &str,
    settings: &Settings,
    s: &Schedule,
    expected_sound: bool,
) -> Result<Value> {
    let data = w.output(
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
    let mut range = None;
    let mut matched = None;
    let mut info = Value::Null;
    if settings.hdr() {
        crate::hdr::check(video)?;
        let stats: Stats = crate::project::read_json(&job.join("luminance.json"))?;
        info = inspect::signal(w, job, movie, video, &stats)?;
        {
            let decoded = scan(
                w,
                job,
                movie,
                &Plane::from(settings),
                s.frames,
                Pass::Verify,
            )?;
            ensure!(
                decoded == stats,
                "decoded HDR frames differ from luminance analysis"
            );
        }
        range = Some(stats.above_white > 0);
        matched = Some(stats.comparison.matched());
        light = json!(stats);
    } else {
        inspect::sdr(video)?;
    }
    let scale = video["time_base"]
        .as_str()
        .and_then(|t| t.strip_prefix("1/"))
        .context("unexpected time_base")?
        .parse::<u64>()?;
    let frames = crate::review::index(job, s)?;
    let (stride, duration) = match s.clock {
        Clock::Fixed {
            fps,
            duration: [n, d],
        } => {
            ensure!(
                scale > 0 && scale.is_multiple_of(fps.numerator()),
                "video time base cannot express exact frames"
            );
            {
                let step = scale / fps.numerator() * fps.denominator();
                ensure!(scale.is_multiple_of(d), "container rounds duration");
                (step, n * (scale / d))
            }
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
    let mut probe_frames = w.spawn(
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
        audio(w, job, movie, s.samples, expected_sound)?
    } else {
        Value::Null
    };
    Ok(
        json!({"mediaInfo":info,"tools":inspect::versions(w,settings.hdr())?,"signalValid":true,"rangeDemonstrated":range,"sourceMatched":matched,"decoded":count,"videoTimeBase":scale,"ptsUnit":stride,"color":if settings.hdr() {"PQ HDR / BT.2020 limited"} else {"sRGB SDR / BT.709 limited"},"luminance":light,"audio":audio}),
    )
}
pub fn still(
    w: &Workers,
    job: &Path,
    movie: &str,
    index: u64,
    path: &str,
    settings: &Settings,
) -> Result<()> {
    if settings.hdr() {
        return crate::hdr::measure::still(w, job, movie, index, path, settings);
    }
    w.execute(ffmpeg(job).args([
        "-i",
        movie,
        "-vf",
        &format!("select=eq(n\\,{index})"),
        "-frames:v",
        "1",
        "-an",
        path,
    ]))?;
    ensure!(fs::metadata(job.join(path))?.len() > 0, "empty picture");
    Ok(())
}
