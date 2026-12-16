use crate::{
    Settings,
    media::{ffmpeg, probe},
    process::{Worker, output},
    project::read_json,
    timeline::Frame,
};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{fs, io::Write, path::Path, process::Command};

pub mod measure;

const MASTER: &str = "G(8500,39850)B(6550,2300)R(35400,14600)WP(15635,16450)L(10000000,1)";
const COLOR: &str =
    "setparams=color_primaries=bt2020:color_trc=smpte2084:colorspace=bt2020nc:range=limited";
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Output {
    pub requested: String,
    pub signal: String,
    pub encoder: String,
    pub reason: Option<String>,
    pub reference_white_nits: Option<u32>,
    pub mastering_peak_nits: Option<u32>,
    pub light_metadata: bool,
}
impl Output {
    pub fn requested(requested: String) -> Self {
        Self {
            requested,
            signal: "pq2020".into(),
            encoder: String::new(),
            reason: None,
            reference_white_nits: Some(aion_color::video::REFERENCE_WHITE as u32),
            mastering_peak_nits: Some(aion_color::video::MASTER_PEAK as u32),
            light_metadata: false,
        }
    }
    pub fn fallback(&mut self, reason: String, live: bool) -> Result<()> {
        ensure!(
            self.requested != "hdr",
            "HDR required but unavailable: {reason}"
        );
        eprintln!("SDR · {reason}");
        self.reason = Some(reason);
        self.signal = "srgb".into();
        self.encoder = if live { "adapter-h264" } else { "libx264" }.into();
        self.light_metadata = false;
        self.reference_white_nits = None;
        self.mastering_peak_nits = None;
        Ok(())
    }
}

#[derive(Debug)]
pub struct Unavailable(pub String);
impl std::fmt::Display for Unavailable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "HDR source unavailable: {}", self.0)
    }
}
impl std::error::Error for Unavailable {}

struct Toolchain {
    encoders: Vec<String>,
    light_metadata: bool,
}

const MAIN10_ENCODERS: [&str; 2] = ["libx265", "hevc_videotoolbox"];

pub fn negotiate(job: &Path, settings: &mut Settings, adapter_hdr: bool) -> Result<()> {
    select(
        settings,
        adapter_hdr,
        || {
            let listing = output(job, ffmpeg(job).arg("-encoders"), 2_000_000)?;
            let help = output(job, ffmpeg(job).args(["-h", "full"]), 4_000_000)?;
            let help = String::from_utf8_lossy(&help);
            Ok(Toolchain {
                encoders: String::from_utf8_lossy(&listing)
                    .split_whitespace()
                    .map(str::to_owned)
                    .collect(),
                light_metadata: help.contains("-content_light")
                    && help.contains("-mastering_display"),
            })
        },
        |s| {
            let result = ramp(job, s);
            let _ = fs::remove_file(job.join("probe.tmp.mp4"));
            ensure!(!job.join("cancel").exists(), "capture cancelled");
            Ok(result)
        },
    )
}

fn select(
    settings: &mut Settings,
    adapter_hdr: bool,
    toolchain: impl FnOnce() -> Result<Toolchain>,
    mut probe: impl FnMut(&Settings) -> Result<Result<()>>,
) -> Result<()> {
    let live = settings.mode == "live";
    if settings.output.requested == "sdr" {
        return settings
            .output
            .fallback("disabled by --color sdr".into(), live);
    }
    if !adapter_hdr {
        return settings
            .output
            .fallback("project adapter only supplies sRGB".into(), live);
    }
    let found = toolchain()?;
    settings.output.light_metadata = found.light_metadata;
    let mut candidates = MAIN10_ENCODERS;
    if live {
        candidates.reverse();
    }
    let mut errors = Vec::new();
    for name in candidates {
        if !found.encoders.iter().any(|x| x == name) {
            continue;
        }
        settings.output.encoder = name.into();
        match probe(settings)? {
            Ok(()) => return Ok(()),
            Err(e) => errors.push(format!("{name}: {e:#}")),
        }
    }
    let reason = if errors.is_empty() {
        "no Main 10 encoder available".into()
    } else {
        format!("Main 10 output probe failed ({})", errors.join(", "))
    };
    settings.output.fallback(reason, live)
}

pub fn codec(cmd: &mut Command, s: &Settings) -> Result<()> {
    match s.output.encoder.as_str() {
        "libx265" => {
            let params = format!(
                "log-level=error:pools=4:frame-threads=3:bframes=0:rc-lookahead=0:\
                colorprim=bt2020:transfer=smpte2084:colormatrix=bt2020nc:\
                chromaloc=1:master-display={MASTER}"
            );
            cmd.args([
                "-c:v",
                "libx265",
                "-preset",
                "ultrafast",
                "-pix_fmt",
                "yuv420p10le",
                "-crf",
                &(s.crf + 1).to_string(),
                "-x265-params",
                &params,
            ]);
        }
        "hevc_videotoolbox" => {
            cmd.args([
                "-c:v",
                "hevc_videotoolbox",
                "-bsf:v",
                "hevc_metadata=chroma_sample_loc_type=1",
                "-pix_fmt",
                "p010le",
                "-realtime",
                if s.mode == "live" { "1" } else { "0" },
                "-b:v",
                &(s.width * s.height * 22).max(2_000_000).to_string(),
            ]);
        }
        _ => bail!("unknown HDR encoder"),
    };
    cmd.args([
        "-bf",
        "0",
        "-profile:v",
        "main10",
        "-tag:v",
        "hvc1",
        "-color_range",
        "tv",
        "-color_primaries",
        "bt2020",
        "-color_trc",
        "smpte2084",
        "-colorspace",
        "bt2020nc",
        "-chroma_sample_location",
        "center",
    ]);
    Ok(())
}

pub fn encoder(job: &Path, s: &Settings, file: &str) -> Result<Worker> {
    let fps = s.fps.unwrap_or(60);
    let live = s.mode == "live";
    let filter = if live {
        format!("trim=start_frame=1,setpts=PTS-STARTPTS,{COLOR}")
    } else {
        COLOR.to_owned()
    };
    let mut cmd = ffmpeg(job);
    cmd.args([
        "-f",
        "rawvideo",
        "-pixel_format",
        "p010le",
        "-video_size",
        &format!("{}x{}", s.width, s.height),
        "-framerate",
        &fps.to_string(),
        "-i",
        "pipe:0",
        "-an",
        "-vf",
        &filter,
    ]);
    codec(&mut cmd, s)?;
    cmd.args([
        "-video_track_timescale",
        &if s.mode == "live" {
            1_000_000
        } else {
            fps * 1000
        }
        .to_string(),
        "-fps_mode",
        "passthrough",
        file,
    ]);
    let mut worker = Worker::spawn(&mut cmd, job, true, false)?;
    if live {
        let mut black = vec![0; s.frame_bytes()];
        let (y, uv) = black.split_at_mut(s.frame_bytes() / 3 * 2);
        for (plane, code) in [(y, 64u16), (uv, 512u16)] {
            for word in plane.as_chunks_mut::<2>().0 {
                word.copy_from_slice(&(code << 6).to_le_bytes());
            }
        }
        worker.input.as_mut().unwrap().write_all(&black)?;
        worker.progress();
    }
    Ok(worker)
}

pub fn validate_p010(data: &[u8]) -> Result<()> {
    fn plane(data: &[u8], lo: u16, hi: u16) -> bool {
        let mut invalid = 0u16;
        for pair in data.as_chunks::<2>().0 {
            let word = u16::from_le_bytes(*pair);
            invalid |= word & 63;
            invalid |= u16::from((word >> 6).wrapping_sub(lo) > hi - lo);
        }
        invalid == 0
    }
    let (y, uv) = data.split_at(data.len() / 3 * 2);
    ensure!(
        data.len().is_multiple_of(12) && plane(y, 64, 940) && plane(uv, 64, 960),
        "invalid P010 alignment or limited-range codes"
    );
    Ok(())
}

pub fn check(video: &Value) -> Result<()> {
    ensure!(
        video["codec_name"] == "hevc"
            && video["codec_tag_string"] == "hvc1"
            && video["profile"] == "Main 10"
            && video["pix_fmt"] == "yuv420p10le",
        "expected HEVC Main 10 / hvc1"
    );
    ensure!(
        video["color_space"] == "bt2020nc"
            && video["color_primaries"] == "bt2020"
            && video["color_transfer"] == "smpte2084"
            && video["color_range"] == "tv"
            && video["chroma_location"] == "center",
        "missing or contradictory BT.2020 / PQ / limited-range / centered 4:2:0 signaling"
    );
    Ok(())
}

fn ramp(job: &Path, s: &Settings) -> Result<()> {
    let file = "probe.tmp.mp4";
    let mut encoder = encoder(job, s, file)?;
    let mut data = vec![0u8; s.frame_bytes()];
    let count = (s.width * s.height) as usize;
    let codes = [64u16, 509, 573, 723];
    for (i, px) in data.as_chunks_mut::<2>().0.iter_mut().enumerate() {
        let value = if i < count { codes[i * 4 / count] } else { 512 };
        px.copy_from_slice(&(value << 6).to_le_bytes());
    }
    for _ in 0..2 {
        encoder.input.as_mut().unwrap().write_all(&data)?;
    }
    encoder.finish()?;
    let probe: Value = serde_json::from_slice(&output(
        job,
        probe(job).args(["-show_streams", "-of", "json", file]),
        131072,
    )?)?;
    check(&probe["streams"][0])?;
    let stream = &probe["streams"][0];
    ensure!(
        stream["nb_frames"] == "2" && stream["start_pts"] == 0,
        "unexpected HDR pre-roll or timestamps"
    );
    let raw = output(
        job,
        ffmpeg(job).args([
            "-i",
            file,
            "-frames:v",
            "1",
            "-threads:v",
            "1",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "yuv420p10le",
            "pipe:1",
        ]),
        data.len(),
    )?;
    ensure!(raw.len() == data.len(), "short Main 10 probe");
    for (i, expected) in codes.into_iter().enumerate() {
        let p = ((2 * i + 1) * s.height as usize / 8 * s.width as usize + s.width as usize / 2) * 2;
        let code = u16::from_le_bytes([raw[p], raw[p + 1]]);
        ensure!(
            code.abs_diff(expected) <= 5,
            "PQ probe expected {expected} decoded {code}"
        );
    }
    Ok(())
}

pub fn tag(cmd: &mut Command, s: &Settings, m: &measure::Stats) {
    if s.output.light_metadata {
        cmd.args([
            "-mastering_display",
            MASTER,
            "-content_light",
            &format!("{},{}", m.max_cll, m.max_fall),
        ]);
    }
}

pub fn validate_stats(job: &Path, s: &Settings, video: &Value) -> Result<measure::Stats> {
    let stats: measure::Stats = read_json(&job.join("luminance.json"))?;
    if s.output.light_metadata {
        let tags = video["side_data_list"]
            .as_array()
            .context("missing mastering metadata")?;
        ensure!(
            tags.iter()
                .any(|v| v["side_data_type"] == "Mastering display metadata"
                    && v["max_luminance"] == "10000000/10000"
                    && v["red_x"] == "35400/50000"
                    && v["green_x"] == "8500/50000"
                    && v["blue_x"] == "6550/50000"
                    && v["red_y"] == "14600/50000"
                    && v["green_y"] == "39850/50000"
                    && v["blue_y"] == "2300/50000"
                    && v["white_point_x"] == "15635/50000"
                    && v["white_point_y"] == "16450/50000"
                    && v["min_luminance"] == "1/10000"),
            "wrong mastering target"
        );
        ensure!(
            tags.iter()
                .any(|v| v["side_data_type"] == "Content light level metadata"
                    && v["max_content"] == stats.max_cll
                    && v["max_average"] == stats.max_fall),
            "missing or incorrect measured MaxCLL / MaxFALL"
        );
    }
    Ok(stats)
}

pub fn timing(frames: &[Frame], duration: u64) -> Result<String> {
    fn tree(f: &[Frame]) -> String {
        let mid = f.len() / 2;
        if mid == 0 {
            return f[0].pts.to_string();
        }
        format!(
            "if(lt(N,{}),{},{})",
            f[mid].index,
            tree(&f[..mid]),
            tree(&f[mid..])
        )
    }
    let last = frames.last().context("empty live capture")?;
    let tail = duration
        .checked_sub(last.pts)
        .context("invalid last frame")?;
    Ok(format!(
        "setts=ts='{}':duration={tail}:time_base=1/1000000",
        tree(frames)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(color: &str, mode: &str) -> Settings {
        Settings {
            scene: "orbit".into(),
            quality: "full".into(),
            profile: "draft".into(),
            width: 16,
            height: 16,
            fit: "pad".into(),
            crf: 21,
            fps: Some(60),
            mode: mode.into(),
            overlay: None,
            output: Output::requested(color.into()),
        }
    }

    fn toolchain(encoders: &[&str]) -> Result<Toolchain> {
        Ok(Toolchain {
            encoders: encoders.iter().map(|&e| e.to_owned()).collect(),
            light_metadata: true,
        })
    }

    fn unreachable_toolchain() -> Result<Toolchain> {
        bail!("toolchain queried")
    }

    fn accept(_: &Settings) -> Result<Result<()>> {
        Ok(Ok(()))
    }

    #[test]
    fn sdr_request_skips_the_toolchain() {
        let mut offline = settings("auto", "offline");
        offline.output.requested = "sdr".into();
        select(&mut offline, true, unreachable_toolchain, accept).unwrap();
        assert_eq!(offline.output.signal, "srgb");
        assert_eq!(offline.output.encoder, "libx264");
        assert_eq!(
            offline.output.reason.as_deref(),
            Some("disabled by --color sdr")
        );
        assert_eq!(offline.output.reference_white_nits, None);
        let mut live = settings("sdr", "live");
        select(&mut live, true, unreachable_toolchain, accept).unwrap();
        assert_eq!(live.output.encoder, "adapter-h264");
    }

    #[test]
    fn adapter_without_hdr_falls_back_or_fails_when_required() {
        let mut auto = settings("auto", "offline");
        select(&mut auto, false, unreachable_toolchain, accept).unwrap();
        assert_eq!(auto.output.signal, "srgb");
        assert_eq!(
            auto.output.reason.as_deref(),
            Some("project adapter only supplies sRGB")
        );
        assert!(!auto.hdr());
        let mut required = settings("hdr", "offline");
        let error = select(&mut required, false, unreachable_toolchain, accept).unwrap_err();
        assert_eq!(
            error.to_string(),
            "HDR required but unavailable: project adapter only supplies sRGB"
        );
    }

    #[test]
    fn missing_main10_encoder_falls_back() {
        let mut s = settings("auto", "offline");
        select(&mut s, true, || toolchain(&["libx264", "aac"]), accept).unwrap();
        assert_eq!(s.output.signal, "srgb");
        assert_eq!(
            s.output.reason.as_deref(),
            Some("no Main 10 encoder available")
        );
        assert!(!s.output.light_metadata);
        let mut required = settings("hdr", "offline");
        let error = select(&mut required, true, || toolchain(&["libx264"]), accept).unwrap_err();
        assert!(error.to_string().contains("no Main 10 encoder available"));
    }

    #[test]
    fn offline_prefers_x265_and_live_prefers_videotoolbox() {
        for (mode, first) in [("offline", "libx265"), ("live", "hevc_videotoolbox")] {
            let mut s = settings("auto", mode);
            let mut tried = Vec::new();
            select(
                &mut s,
                true,
                || toolchain(&["hevc_videotoolbox", "libx265"]),
                |s| {
                    tried.push(s.output.encoder.clone());
                    Ok(Ok(()))
                },
            )
            .unwrap();
            assert_eq!(tried, [first]);
            assert_eq!(s.output.encoder, first);
            assert_eq!(s.output.signal, "pq2020");
            assert!(s.output.light_metadata && s.hdr());
        }
    }

    #[test]
    fn failed_probe_moves_to_the_next_encoder() {
        let mut s = settings("auto", "offline");
        select(
            &mut s,
            true,
            || toolchain(&["libx265", "hevc_videotoolbox"]),
            |s| {
                Ok(match s.output.encoder.as_str() {
                    "libx265" => Err(anyhow::anyhow!("PQ probe expected 723 decoded 700")),
                    _ => Ok(()),
                })
            },
        )
        .unwrap();
        assert_eq!(s.output.encoder, "hevc_videotoolbox");
        assert_eq!(s.output.reason, None);
    }

    #[test]
    fn every_failed_probe_is_reported_in_the_fallback() {
        let mut s = settings("auto", "live");
        select(
            &mut s,
            true,
            || toolchain(&["libx265", "hevc_videotoolbox"]),
            |s| Ok(Err(anyhow::anyhow!("{} refused", s.output.encoder))),
        )
        .unwrap();
        assert_eq!(s.output.signal, "srgb");
        assert_eq!(s.output.encoder, "adapter-h264");
        assert_eq!(
            s.output.reason.as_deref(),
            Some(
                "Main 10 output probe failed (hevc_videotoolbox: hevc_videotoolbox refused, libx265: libx265 refused)"
            )
        );
    }

    #[test]
    fn cancellation_during_a_probe_aborts_negotiation() {
        let mut s = settings("auto", "offline");
        let error = select(
            &mut s,
            true,
            || toolchain(&["libx265", "hevc_videotoolbox"]),
            |_| bail!("capture cancelled"),
        )
        .unwrap_err();
        assert_eq!(error.to_string(), "capture cancelled");
        assert_eq!(s.output.signal, "pq2020");
    }
}
