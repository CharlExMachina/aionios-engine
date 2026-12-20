use super::{Pass, Plane, Stats, Workers, ffmpeg, probe, scan};
use crate::{hdr, project::digest};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{path::Path, process::Command};

pub fn version(w: &Workers, tool: &str) -> Result<String> {
    let flag = if tool == "mediainfo" {
        "--Version"
    } else {
        "-version"
    };
    let data = w
        .output(Command::new(tool).arg(flag), 65536)
        .with_context(|| format!("install {tool} for media verification"))?;
    let text = std::str::from_utf8(&data)?.trim();
    Ok(text
        .lines()
        .take(if tool == "mediainfo" { 2 } else { 1 })
        .collect::<Vec<_>>()
        .join(" "))
}

pub fn versions(w: &Workers, hdr: bool) -> Result<Value> {
    Ok(
        json!({"ffmpeg":version(w,"ffmpeg")?,"ffprobe":version(w,"ffprobe")?,
        "mediainfo":hdr.then(||version(w,"mediainfo")).transpose()?}),
    )
}

fn number(v: &Value) -> Result<u64> {
    if let Some(n) = v.as_u64() {
        return Ok(n);
    }
    Ok(v.as_str()
        .and_then(|text| text.split_whitespace().next())
        .context("expected a media measurement")?
        .parse()?)
}

fn corroborate(v: &Value, video: &Value, stats: &Stats) -> Result<()> {
    for (key, expected) in [
        ("Format", "HEVC"),
        ("Format_Profile", "Main 10"),
        ("CodecID", "hvc1"),
        ("ChromaSubsampling", "4:2:0"),
        ("ChromaSubsampling_Position", "Type 1"),
        ("colour_range", "Limited"),
        ("colour_primaries", "BT.2020"),
        ("transfer_characteristics", "PQ"),
        ("matrix_coefficients", "BT.2020 non-constant"),
        ("MasteringDisplay_ColorPrimaries", "BT.2020"),
    ] {
        ensure!(
            v[key] == expected,
            "MediaInfo reports {key} {}, expected {expected}",
            v[key]
        );
    }
    for (key, value) in [
        ("Width", number(&video["width"])?),
        ("Height", number(&video["height"])?),
        ("FrameCount", stats.frames),
        ("BitDepth", 10),
        ("MaxCLL", u64::from(stats.max_cll)),
        ("MaxFALL", u64::from(stats.max_fall)),
    ] {
        ensure!(
            number(&v[key]).with_context(|| format!("missing MediaInfo {key}"))? == value,
            "MediaInfo {key} disagrees with measured signal"
        );
    }
    let mastering = v["MasteringDisplay_Luminance"]
        .as_str()
        .context("missing MediaInfo mastering range")?;
    ensure!(
        mastering.contains("min: 0.0001 cd/m2") && mastering.contains("max: 1000 cd/m2"),
        "MediaInfo mastering volume differs"
    );
    for key in [
        "MasteringDisplay_ColorPrimaries_Source",
        "MasteringDisplay_Luminance_Source",
        "MaxCLL_Source",
        "MaxFALL_Source",
    ] {
        if let Some(label) = v[key].as_str() {
            ensure!(
                label.contains("Container") && label.contains("Stream"),
                "MediaInfo found inconsistent HDR metadata in {key}"
            );
        }
    }
    let length = video["duration"]
        .as_str()
        .context("missing FFprobe duration")?
        .parse::<f64>()?;
    let observed = v["Duration"]
        .as_str()
        .context("missing MediaInfo duration")?
        .parse::<f64>()?;
    ensure!(
        (length - observed).abs() <= 0.001,
        "MediaInfo and FFprobe durations disagree"
    );
    Ok(())
}

pub fn signal(w: &Workers, job: &Path, movie: &str, video: &Value, stats: &Stats) -> Result<Value> {
    hdr::check(video)?;
    hdr::validate_stats(stats, video)?;
    hdr::metadata::verify(&job.join(movie), stats.max_cll, stats.max_fall)?;
    let data = w
        .output(
            Command::new("mediainfo")
                .current_dir(job)
                .args(["--Output=JSON", movie]),
            1024 * 1024,
        )
        .context("MediaInfo is required to verify HDR10")?;
    let document: Value = serde_json::from_slice(&data)?;
    let measured = document["media"]["track"]
        .as_array()
        .context("no MediaInfo tracks")?
        .iter()
        .find(|v| v["@type"] == "Video")
        .context("MediaInfo could not find the video")?;
    corroborate(measured, video, stats)?;
    Ok(
        json!({"library":document["creatingLibrary"]["version"],"profile":measured["Format_Profile"],
        "duration":measured["Duration"],"maxCll":measured["MaxCLL"],"maxFall":measured["MaxFALL"],
        "mastering":measured["MasteringDisplay_Luminance"],"source":measured["MaxCLL_Source"]}),
    )
}

pub fn sdr(video: &Value) -> Result<()> {
    ensure!(
        video["codec_name"] == "h264"
            && video["pix_fmt"] == "yuv420p"
            && video["color_space"] == "bt709"
            && video["color_primaries"] == "bt709"
            && video["color_transfer"] == "iec61966-2-1"
            && video["color_range"] == "tv",
        "unexpected SDR transform"
    );
    Ok(())
}

pub fn movie(w: &Workers, path: &Path, color: Option<&str>) -> Result<Value> {
    let path = path.canonicalize()?;
    let dir = path.parent().context("missing movie directory")?;
    let file = path.to_str().context("movie filename must be UTF-8")?;
    let header = w.output(
        probe(dir).args(["-show_streams", "-of", "json", file]),
        131072,
    )?;
    let doc: Value = serde_json::from_slice(&header)?;
    let mut tracks = doc["streams"]
        .as_array()
        .context("no tracks")?
        .iter()
        .filter(|v| v["codec_type"] == "video");
    let video = tracks.next().context("no video track")?;
    ensure!(tracks.next().is_none(), "expected a single video");
    let transfer = video["color_transfer"].as_str().unwrap_or("unspecified");
    let actual = match transfer {
        "smpte2084" => "hdr",
        "iec61966-2-1" => "sdr",
        _ => anyhow::bail!("unsupported video transfer {transfer}. HDR10 requires PQ (smpte2084)"),
    };
    if let Some(requested) = color {
        ensure!(
            requested == actual,
            "requested {requested}, found {actual} with transfer {transfer}"
        );
    }
    let hdr = actual == "hdr";
    let plane = Plane {
        width: u32::try_from(number(&video["width"])?)?,
        height: u32::try_from(number(&video["height"])?)?,
    };
    crate::protocol::validate_size(plane.width, plane.height)?;
    let frames = number(&video["nb_frames"])?;
    ensure!(
        (1..=crate::timeline::MAX_FRAMES).contains(&frames),
        "unsupported number of pictures"
    );
    let (range, mut light, info) = if hdr {
        hdr::check(video)?;
        let stats = scan(w, dir, file, &plane, frames, Pass::Inspect)?;
        let info = signal(w, dir, file, video, &stats)?;
        (Some(stats.above_white > 0), json!(stats), info)
    } else {
        sdr(video)?;
        w.execute(ffmpeg(dir).args(["-i", file, "-f", "null", "-"]))?;
        (None, Value::Null, Value::Null)
    };
    if let Some(light) = light.as_object_mut() {
        light.remove("comparison");
        light.remove("transform");
    }
    Ok(
        json!({"ok":true,"movie":path,"hash":digest(&path)?,"frames":frames,"color":actual,"signalValid":true,
        "rangeDemonstrated":range,"sourceMatched":null,"gameplay":null,
        "luminance":light,"mediaInfo":info,"tools":versions(w,hdr)?}),
    )
}
