use crate::{
    media,
    process::Workers,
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
        "take.aion",
        "receipt.json",
        "presentation.json",
        "request.json",
        "preview.png",
        "schedule.json",
        "audio.f32",
        "luminance.json",
        "heatmap.png",
        "source.jsonl",
    ] {
        if matches!(name, "heatmap.png" | "luminance.json" | "source.jsonl") && !m.settings.hdr() {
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
    let receipt: crate::protocol::Receipt = read_json(&job.join("receipt.json"))?;
    let take = crate::project::take_file(&job.join("take.aion"))?;
    receipt.check(&take, &m.settings, &m.schedule)?;
    let appearance: Value = read_json(&job.join("presentation.json"))?;
    ensure!(
        appearance == serde_json::to_value(&receipt.presentation)?
            && m.checks["digest"] == receipt.digest
            && m.checks["gameplay"] == json!(receipt.gameplay)
            && m.checks["expectedSound"] == receipt.expected_sound,
        "manifest differs from playback receipt"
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
pub fn verify(w: &Workers, project: &Project, id: &str, color: Option<&str>) -> Result<Value> {
    let path = Path::new(id);
    let job = if path.is_file() {
        let movie = path.canonicalize()?;
        if movie.file_name().is_none_or(|f| f != "movie.mp4")
            || !movie.with_file_name("manifest.json").is_file()
        {
            return media::inspect::movie(w, &movie, color);
        }
        movie
            .parent()
            .context("missing capture directory")?
            .to_path_buf()
    } else {
        project.job(id)?
    };
    let m = open(project, &job)?;
    if let Some(color) = color {
        ensure!(
            color == m.settings.output.requested,
            "requested {color}, capture uses {}",
            m.settings.output.requested
        );
    }
    let frames = index(&job, &m.schedule)?;
    let report = media::verify(
        w,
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
    w: &Workers,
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
        crate::timeline::Clock::Fixed { fps, .. } => {
            let margin = (around_ms * s.hz).div_ceil(1000);
            let first = frames
                .partition_point(|f| f.tick < tick.saturating_sub(margin))
                .saturating_sub(1) as u64;
            let end =
                ((frames.partition_point(|f| f.tick <= tick + margin) + 1) as u64).min(s.frames);
            let sample = |i: u64| (i * 48000 * fps.denominator() / fps.numerator()).min(s.samples);
            (first, end, sample(first), sample(end))
        }
        crate::timeline::Clock::Observed { duration_us } => {
            let (lo, hi) = match match_info {
                Match::Exact { frame } => (frame.pts, frame.pts),
                Match::Bracketed { before, after } => (before.pts, after.pts),
                Match::Unavailable => unreachable!(),
            };
            let first = frames.partition_point(|f| f.pts < lo.saturating_sub(around_ms * 1000));
            let end = frames.partition_point(|f| f.pts <= hi + around_ms * 1000);
            let sample =
                |i: usize| (frames.get(i).map_or(duration_us, |f| f.pts) * 48000) / 1000000;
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
    let time_base = match s.clock {
        crate::timeline::Clock::Fixed { fps, .. } => {
            format!("{}:{}", fps.denominator(), fps.numerator())
        }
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
    w.execute(&mut command)?;
    if m.settings.hdr() {
        use crate::hdr::{
            measure::{Pass, Plane, scan},
            metadata,
        };
        let stats = scan(
            w,
            &job,
            &clip,
            &Plane::from(&m.settings),
            end - first,
            Pass::Inspect,
        )?;
        metadata::stamp(&job.join(&clip), stats.max_cll, stats.max_fall)?;
        let report = media::inspect::movie(w, &job.join(&clip), Some("hdr"))?;
        ensure!(
            report["luminance"]["decodedBlake3"] == stats.decoded_blake3,
            "review pixels changed after tagging"
        );
        out.insert("signalValid".into(), report["signalValid"].clone());
    }
    let indices = match match_info {
        Match::Exact { frame } => vec![frame.index],
        Match::Bracketed { before, after } => vec![before.index, after.index],
        Match::Unavailable => unreachable!(),
    };
    let mut stills = Vec::new();
    for i in indices {
        let name = format!("{folder}/frame-{i}.png");
        media::still(w, &job, "movie.mp4", i, &name, &m.settings)?;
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
