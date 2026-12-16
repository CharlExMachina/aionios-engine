use crate::{
    media,
    process::execute,
    project::{ManifestOut, Project, digest, read_json, write_json},
    timeline::{Event, Frame, Match, locate},
};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::{BufRead, BufReader},
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

fn open(project: &Project, job: &Path) -> Result<ManifestOut> {
    let m: ManifestOut = read_json(&job.join("manifest.json"))?;
    ensure!(
        m.schema == 1
            && m.project == project.name
            && Some(m.id.as_str()) == job.file_name().and_then(|s| s.to_str()),
        "incorrect capture manifest"
    );
    for name in [
        "movie.mp4",
        "frames.jsonl",
        "events.json",
        "replay.aion",
        "receipt.json",
        "presentation.json",
        "request.json",
        "preview.png",
        "schedule.json",
        "audio.f32",
        "luminance.json",
        "heatmap.png",
    ] {
        if matches!(name, "heatmap.png" | "luminance.json") && !m.settings.hdr() {
            continue;
        }
        if name == "audio.f32" && m.schedule.samples == 0 {
            continue;
        }
        ensure!(
            m.files.get(name) == Some(&digest(&job.join(name))?),
            "artifact changed: {name}"
        );
    }
    let schedule: Value = read_json(&job.join("schedule.json"))?;
    ensure!(
        schedule == serde_json::to_value(&m.schedule)?,
        "schedule differs from the original"
    );
    let request: Value = read_json(&job.join("request.json"))?;
    ensure!(
        request["settings"] == serde_json::to_value(&m.settings)?,
        "settings differ from the original"
    );
    Ok(m)
}
pub(crate) fn index(job: &Path, s: &crate::timeline::Schedule) -> Result<Vec<Frame>> {
    let frames: Vec<Frame> = BufReader::new(File::open(job.join("frames.jsonl"))?)
        .lines()
        .map(|l| Ok(serde_json::from_str(&l?)?))
        .collect::<Result<_>>()?;
    s.validate(&frames)?;
    Ok(frames)
}
pub fn verify(project: &Project, id: &str) -> Result<Value> {
    let job = project.job(id)?;
    let m = open(project, &job)?;
    let frames = index(&job, &m.schedule)?;
    let report = media::verify(
        &job,
        "movie.mp4",
        &m.settings,
        &m.schedule,
        m.checks["expectedSound"]
            .as_bool()
            .context("missing sound check")?,
    )?;
    Ok(
        json!({"ok":true,"id":id,"integrity":true,"frames":frames.len(),"media":report,"recordedDigest":m.checks["digest"]}),
    )
}

pub fn review(
    project: &Project,
    id: &str,
    event: &str,
    occurrence: usize,
    around_ms: u64,
) -> Result<Value> {
    ensure!(
        occurrence > 0 && around_ms <= 60_000,
        "occurrence starts at 1, review window is at most 60 seconds per side"
    );
    let job = project.job(id)?;
    let m = open(project, &job)?;
    let s = &m.schedule;
    let frames = index(&job, &m.schedule)?;
    let events: Vec<Event> = read_json(&job.join("events.json"))?;
    let selected = events
        .iter()
        .filter(|e| e.name == event && (s.first..s.end).contains(&e.tick))
        .nth(occurrence - 1)
        .with_context(|| format!("no {event} #{occurrence} in shot [{}, {})", s.first, s.end))?;
    let tick = selected.tick;
    let match_info = locate(&frames, tick);
    let mut result = serde_json::to_value(&match_info)?;
    let out = result.as_object_mut().unwrap();
    out.insert("ok".into(), json!(true));
    out.insert("id".into(), json!(id));
    out.insert("event".into(), json!(event));
    out.insert("occurrence".into(), json!(occurrence));
    out.insert("tick".into(), json!(tick));
    out.insert("sample".into(), json!(s.sample(tick)));
    if matches!(match_info, Match::Unavailable) {
        return Ok(result);
    }
    let (first, end, a, b) = match s.clock {
        crate::timeline::Clock::Fixed { stride, .. } => {
            let margin = (around_ms * s.hz).div_ceil(1000);
            let first = (tick - s.first).saturating_sub(margin) / stride;
            let end = ((tick - s.first + margin).div_ceil(stride) + 1).min(s.frames);
            (
                first,
                end,
                first * (s.samples / s.frames),
                end * (s.samples / s.frames),
            )
        }
        crate::timeline::Clock::Observed { duration_us } => {
            let (lo, hi) = match match_info {
                Match::Exact { frame } => (frame.pts, frame.pts),
                Match::Bracketed { before, after } => (before.pts, after.pts),
                Match::Unavailable => unreachable!(),
            };
            let first = frames.partition_point(|f| f.pts < lo.saturating_sub(around_ms * 1000));
            let end = frames.partition_point(|f| f.pts <= hi + around_ms * 1000);
            let sample = |i: usize| {
                (frames.get(i).map_or(duration_us, |f| f.pts) * 48000 + 500000) / 1000000
            };
            (first as u64, end as u64, sample(first), sample(end))
        }
    };
    let folder = format!(
        "reviews/r{:x}",
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    );
    let dir = job.join(&folder);
    fs::create_dir_all(&dir)?;
    let mut command = media::ffmpeg(&job);
    let clip = format!("{folder}/clip.mp4");
    // Keep variable-rate samples on the microsecond grid. Explicit rationals
    // also work on FFmpeg 5, which does not support "demux" here.
    let time_base = match s.clock {
        crate::timeline::Clock::Fixed { fps, .. } => format!("1:{fps}"),
        crate::timeline::Clock::Observed { .. } => "1:1000000".to_string(),
    };
    command.args([
        "-i",
        "movie.mp4",
        "-vf",
        &format!("trim=start_frame={first}:end_frame={end},setpts=PTS-STARTPTS"),
    ]);
    if m.settings.hdr() {
        crate::hdr::codec(&mut command, &m.settings)?;
    } else {
        command.args(["-c:v", "libx264", "-crf", "14", "-preset", "veryfast"]);
    }
    command.args(["-fps_mode", "passthrough", "-enc_time_base:v", &time_base]);
    if s.samples > 0 {
        command.args([
            "-af",
            &format!(
                "atrim=start_sample={}:end_sample={},asetpts=PTS-STARTPTS",
                a, b
            ),
            "-c:a",
            "aac",
            "-b:a",
            "160k",
        ]);
    }
    command.args([
        "-movie_timescale",
        "6000000",
        "-movflags",
        "+faststart",
        &clip,
    ]);
    execute(&job, &mut command)?;
    let indices = match match_info {
        Match::Exact { frame } => vec![frame.index],
        Match::Bracketed { before, after } => vec![before.index, after.index],
        Match::Unavailable => unreachable!(),
    };
    let mut stills = Vec::new();
    for i in indices {
        let name = format!("{folder}/frame-{i}.png");
        media::still(&job, "movie.mp4", i, &name, &m.settings)?;
        stills.push(job.join(name));
    }
    out.insert("sourceFrames".into(), json!([first, end]));
    out.insert("review".into(), json!(dir.join("review.json")));
    out.insert("clip".into(), json!(job.join(&clip)));
    out.insert("stills".into(), json!(stills));
    write_json(
        &dir.join("review.json"),
        &json!({"source":id,"result":result,"event":selected,"frames":&frames[first as usize..end as usize]}),
    )?;
    Ok(result)
}
