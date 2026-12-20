use crate::{
    Settings,
    media::{ffmpeg, probe},
    process::{Worker, Workers},
    timeline::Frame,
};
use anyhow::{Context, Result, bail, ensure};
use serde_json::Value;
use std::{fs, io::Write, path::Path, process::Command};

pub mod measure;
pub mod metadata;

const MASTER: &str = "G(8500,39850)B(6550,2300)R(35400,14600)WP(15635,16450)L(10000000,1)";
const COLOR: &str =
    "setparams=color_primaries=bt2020:color_trc=smpte2084:colorspace=bt2020nc:range=limited";
const MAIN10_ENCODERS: [&str; 2] = ["libx265", "hevc_videotoolbox"];

pub fn available(
    w: &Workers,
    inventory: &crate::protocol::Inventory,
    color: &str,
) -> Result<String> {
    ensure!(
        inventory.hdr || color == "sdr",
        "{}",
        inventory
            .reason
            .as_deref()
            .unwrap_or("no linear scene target")
    );
    let mut settings = Settings {
        scene: inventory.default_scene.clone(),
        renderer: inventory.renderer.clone(),
        quality: inventory.qualities[0].clone(),
        profile: "draft".into(),
        width: 192,
        height: 108,
        fit: "pad".into(),
        crf: 21,
        fps: Some(crate::timeline::Rate::new(30, 1)?),
        hud: true,
        exact: false,
        restyle: false,
        output: crate::protocol::Output::requested(color)?,
    };
    let path = std::env::temp_dir().join(format!("aionios-{color}-{}", std::process::id()));
    fs::create_dir(&path)?;
    let result = negotiate(w, &path, &mut settings);
    let _ = fs::remove_dir(&path);
    result?;
    Ok(settings.output.encoder)
}

pub fn negotiate(w: &Workers, job: &Path, settings: &mut Settings) -> Result<()> {
    let listing = w.output(ffmpeg(job).arg("-encoders"), 2_000_000)?;
    let listing = String::from_utf8_lossy(&listing);
    ensure!(
        listing.split_whitespace().any(|name| name == "aac"),
        "install FFmpeg with the AAC encoder"
    );
    if !settings.hdr() {
        ensure!(
            listing.split_whitespace().any(|e| e == "libx264"),
            "SDR requires the libx264 encoder"
        );
        return Ok(());
    }
    crate::media::inspect::version(w, "mediainfo")?;
    let mut errors = Vec::new();
    for name in MAIN10_ENCODERS {
        if !listing.split_whitespace().any(|e| e == name) {
            continue;
        }
        settings.output.encoder = name.into();
        let result = ramp(w, job, settings);
        let _ = fs::remove_file(job.join("probe.tmp.mp4"));
        ensure!(!w.cancelled(), "capture cancelled");
        match result {
            Ok(()) => return Ok(()),
            Err(e) => errors.push(format!("{name} {e:#}")),
        }
    }
    ensure!(
        !errors.is_empty(),
        "HDR requires a Main 10 encoder. Install FFmpeg with libx265 or use --color sdr"
    );
    bail!("HDR output probe failed. {}", errors.join(", "))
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
                "0",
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

pub fn encoder<'w>(
    w: &'w Workers,
    job: &Path,
    s: &Settings,
    file: &str,
    scale: u64,
) -> Result<Worker<'w>> {
    let fps = s.fps.unwrap_or(crate::timeline::Rate::new(60, 1)?);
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
        COLOR,
    ]);
    codec(&mut cmd, s)?;
    cmd.args([
        "-video_track_timescale",
        &scale.to_string(),
        "-fps_mode",
        "passthrough",
        file,
    ]);
    w.spawn(&mut cmd, true, false)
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

fn ramp(w: &Workers, job: &Path, s: &Settings) -> Result<()> {
    let file = "probe.tmp.mp4";
    let mut encoder = encoder(
        w,
        job,
        s,
        file,
        s.fps.map_or(1_000_000, |fps| fps.numerator() * 1000),
    )?;
    let mut data = vec![0u8; s.frame_bytes()?];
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
    let probe: Value = serde_json::from_slice(&w.output(
        probe(job).args(["-show_streams", "-of", "json", file]),
        131072,
    )?)?;
    check(&probe["streams"][0])?;
    let stream = &probe["streams"][0];
    ensure!(
        stream["nb_frames"] == "2" && stream["start_pts"] == 0,
        "unexpected HDR pre-roll or timestamps"
    );
    let raw = w.output(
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

pub fn validate_stats(stats: &measure::Stats, video: &Value) -> Result<()> {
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
    Ok(())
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

    #[test]
    fn strict_signal_rejects_contradictory_color_or_range() {
        let mut video = serde_json::json!({
            "codec_name":"hevc","codec_tag_string":"hvc1","profile":"Main 10","pix_fmt":"yuv420p10le",
            "color_space":"bt2020nc","color_primaries":"bt2020","color_transfer":"smpte2084",
            "color_range":"tv","chroma_location":"center"
        });
        check(&video).unwrap();
        for field in [
            "codec_name",
            "codec_tag_string",
            "profile",
            "pix_fmt",
            "color_space",
            "color_primaries",
            "color_transfer",
            "color_range",
            "chroma_location",
        ] {
            let value = video[field].take();
            assert!(check(&video).is_err());
            video[field] = value;
        }
    }

    #[test]
    fn limited_p010_has_zero_padding_and_centered_chroma() {
        let mut row = [64u16, 940, 64, 940, 512, 960].map(|v| (v << 6).to_le_bytes());
        validate_p010(row.as_flattened()).unwrap();
        row[5] = (961u16 << 6).to_le_bytes();
        assert!(validate_p010(row.as_flattened()).is_err());
        row[5] = (512u16 << 6).to_le_bytes();
        row[0][0] |= 1;
        assert!(validate_p010(row.as_flattened()).is_err());
    }
}
