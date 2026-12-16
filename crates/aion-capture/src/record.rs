use crate::{
    hdr, media,
    process::{INTERRUPT, Worker},
    project::{ManifestOut, Project, Request, digest, write_json},
    timeline::{Event, Frame, Schedule, Source},
};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::{BufRead, BufReader, BufWriter, Read, Write},
    path::Path,
    process::Command,
    sync::atomic::Ordering,
    time::Instant,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Picture {
    index: u64,
    tick: u64,
    bytes: usize,
    pose: Option<String>,
    pts: Option<u64>,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Proof {
    schema: u32,
    through: u64,
    digest: String,
    width: u32,
    height: u32,
    quality: String,
    color: String,
    events: Vec<Event>,
    presentation: Value,
    gameplay: Option<bool>,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Receipt {
    through: u64,
    digest: String,
    expected_sound: bool,
    details: Value,
}

/// One JSON record followed, only for a picture, by exactly the declared
/// raster. Reject truncated, repeated or out-of-order records before encoding.
fn line<T: for<'a> Deserialize<'a>>(stream: &mut impl BufRead, limit: usize) -> Result<T> {
    let mut buf = Vec::with_capacity(limit.min(2048));
    stream.take(limit as u64 + 1).read_until(b'\n', &mut buf)?;
    ensure!(
        buf.len() <= limit && buf.last() == Some(&b'\n'),
        "adapter exited early or sent an oversized record"
    );
    let value: Value = serde_json::from_slice(&buf)
        .context("expected JSON on adapter stdout. Send diagnostics to stderr")?;
    if let Some(error) = value.get("error").and_then(|e| e.as_str()) {
        bail!("adapter: {error}")
    }
    Ok(serde_json::from_value(value)?)
}
fn status(job: &Path, id: &str, phase: &str, n: u64, total: u64) -> Result<()> {
    write_json(
        &job.join("status.json"),
        &json!({"id":id,"state":"running","pid":std::process::id(),"phase":phase,"frames":n,"total":total}),
    )
}
fn cancelled(job: &Path) -> bool {
    INTERRUPT.load(Ordering::Relaxed) || job.join("cancel").exists()
}
pub fn capture(project: &Project, mut req: Request) -> Result<Value> {
    let (id, job) = project.new_job()?;
    status(&job, &id, "preparing", 0, 0)?;
    eprintln!("capture {id} · {}", job.display());
    let hdr = project
        .module
        .host(&req.settings.scene)
        .map_or(project.module.hdr, |h| h.hdr);
    let attempt = hdr::negotiate(&job, &mut req.settings, hdr)
        .and_then(|()| run(project, &req, &id, &job))
        .or_else(|e| {
            // Only the preflight can return Unavailable. Never silently retry
            // an observation, change the signal mid-take or hide corruption.
            if let Some(reason) = e.downcast_ref::<hdr::Unavailable>()
                && !cancelled(&job)
            {
                req.settings
                    .output
                    .as_mut()
                    .unwrap()
                    .fallback(reason.0.clone(), req.settings.mode == "live")?;
                return run(project, &req, &id, &job);
            }
            Err(e)
        });
    match attempt {
        Ok(value) => {
            write_json(&job.join("status.json"), &value)?;
            Ok(value)
        }
        Err(error) => {
            let state = if cancelled(&job) {
                "cancelled"
            } else {
                "failed"
            };
            for file in [
                "movie.tmp.mp4",
                "pictures.tmp.mp4",
                "pictures.tmp.mkv",
                "packets.tmp",
            ] {
                let _ = fs::remove_file(job.join(file));
            }
            let reason = if state == "cancelled" {
                "Capture cancelled".to_owned()
            } else {
                format!("{error:#}").chars().take(640).collect::<String>()
            };
            let result = json!({"ok":false,"state":state,"id":id,"directory":job,"error":reason});
            // Leave the tape, validated prefix index and diagnostic logs intact.
            let _ = write_json(&job.join("status.json"), &result);
            Ok(result)
        }
    }
}

fn run(project: &Project, req: &Request, id: &str, job: &Path) -> Result<Value> {
    let started = Instant::now();
    let settings = &req.settings;
    let args = project
        .module
        .host(&settings.scene)
        .map_or(&project.module.adapter, |h| &h.adapter);
    let mut cmd = Command::new(&args[0]);
    cmd.current_dir(&project.root).args(&args[1..]);
    let mut adapter = Worker::spawn(&mut cmd, job, true, true)?;
    let mut stream = BufReader::with_capacity(65536, adapter.output.take().unwrap());
    let request = json!({"schema":1,"id":id,"directory":job,"settings":settings,"replay":req.replay,"parent":req.parent});
    write_json(&job.join("request.json"), &request)?;
    let live = settings.mode == "live";
    if live {
        status(job, id, "observing", 0, 0)?;
    }
    adapter.send(&request)?;
    if settings.hdr() {
        let ready: Value = line(&mut stream, 4096).context("HDR preflight")?;
        if let Some(reason) = ready["hdrUnavailable"].as_str() {
            return Err(hdr::Unavailable(reason.to_owned()).into());
        }
        ensure!(
            ready["signal"] == "pq2020" && ready["format"] == "p010le",
            "adapter did not confirm HDR output"
        );
    }
    let mut submitted = Vec::new();
    let source: Source = if live && settings.hdr() {
        let mut encoder = hdr::encoder(job, settings, "pictures.tmp.mp4")?;
        let mut data = vec![0; settings.frame_bytes()];
        let source = loop {
            let entry: Value = line(&mut stream, 65536)?;
            if entry.get("schema").is_some() {
                break serde_json::from_value(entry)?;
            }
            let pic: Picture = serde_json::from_value(entry)?;
            ensure!(
                pic.index == submitted.len() as u64
                    && pic.index < crate::timeline::MAX_FRAMES
                    && pic.bytes == data.len(),
                "incorrect live HDR picture sequence or size"
            );
            let pts = pic.pts.context("missing live timestamp")?;
            stream
                .read_exact(&mut data)
                .context("truncated live HDR frame")?;
            hdr::validate_p010(&data)?;
            encoder.input.as_mut().unwrap().write_all(&data)?;
            encoder.progress();
            adapter.progress();
            submitted.push((pic.tick, pts));
            if pic.index.is_multiple_of(60) {
                status(job, id, "observing", pic.index + 1, 0)?;
            }
        };
        encoder.finish()?;
        source
    } else {
        line(&mut stream, 65536).context("opening gameplay replay")?
    };
    let replay_path = job.join("replay.aion");
    ensure!(
        fs::metadata(&replay_path)
            .context("adapter omitted replay.aion")?
            .len()
            > 0,
        "empty replay"
    );
    let tape = digest(&replay_path)?;
    if let Some(parent) = &req.parent {
        ensure!(
            digest(&project.job(parent)?.join("replay.aion"))? == tape,
            "linked render changed gameplay tape"
        );
    }
    ensure!(
        source.observed.is_some() == live,
        "adapter used the wrong clock"
    );
    let schedule = match settings.fps {
        Some(fps) => Schedule::new(&source, fps, req.range)?,
        None => Schedule::observed(&source)?,
    };
    let s = &schedule;
    write_json(&job.join("schedule.json"), s)?;
    status(job, id, "starting", 0, s.frames)?;
    adapter.send(s)?;
    drop(adapter.input.take());
    let proof: Proof = line(&mut stream, 16 * 1024 * 1024).context("validating presentation")?;
    ensure!(
        proof.schema == 1 && proof.through == s.end - 1 && !proof.digest.is_empty(),
        "invalid native verification range or digest"
    );
    if req.range.end == Some(s.end) {
        ensure!(
            req.expected_end_digest.as_deref() == Some(&proof.digest),
            "gameplay digest changed at the parent end tick"
        );
    }
    ensure!(
        proof.width == settings.width
            && proof.height == settings.height
            && proof.quality == settings.quality
            && proof.color == if settings.hdr() { "pq2020" } else { "srgb" },
        "adapter did not deliver requested dimensions, quality or signal"
    );
    ensure!(
        proof.events.windows(2).all(|e| e[0].tick <= e[1].tick)
            && proof
                .events
                .iter()
                .all(|e| !e.name.is_empty() && e.tick < s.end),
        "unordered or out-of-range event"
    );
    let events: Vec<_> = proof.events.iter().filter(|e| e.tick >= s.first).collect();
    write_json(&job.join("events.json"), &events)?;
    write_json(&job.join("presentation.json"), &proof)?;

    let mut timing = if live {
        let frames: Vec<Frame> = line(&mut stream, 16 * 1024 * 1024).context("live frame index")?;
        s.validate(&frames)?;
        if settings.hdr() {
            ensure!(
                frames.iter().map(|f| (f.tick, f.pts)).eq(submitted),
                "live timestamps disagree with the encoded pictures"
            );
        }
        let mut indices = BufWriter::new(File::create(job.join("frames.jsonl"))?);
        for frame in &frames {
            serde_json::to_writer(&mut indices, frame)?;
            indices.write_all(b"\n")?;
        }
        indices.flush()?;
        crate::timeline::statistics(&frames, s.hz)
    } else {
        let mut encoder = media::encoder(job, settings, s)?;
        let mut indices = BufWriter::new(File::create(job.join("frames.jsonl"))?);
        let mut raster = vec![0u8; settings.frame_bytes()];
        let mut last_status = Instant::now();
        let rendering = Instant::now();
        for i in 0..s.frames {
            let tick = s.tick(i).context("invalid fixed timeline")?;
            let item: Picture = line(&mut stream, 4096)
                .with_context(|| format!("missing frame {i} at tick {tick}"))?;
            ensure!(
                item.index == i && item.tick == tick && item.bytes == raster.len(),
                "expected frame {i} tick {tick} with {} bytes, got frame {} tick {} with {} bytes",
                raster.len(),
                item.index,
                item.tick,
                item.bytes
            );
            stream
                .read_exact(&mut raster)
                .with_context(|| format!("short raster frame {i} at tick {tick}"))?;
            adapter.progress();
            if settings.hdr() {
                hdr::validate_p010(&raster)?;
            }
            let hash = blake3::hash(&raster).to_hex().to_string();
            encoder
                .input
                .as_mut()
                .unwrap()
                .write_all(&raster)
                .with_context(|| format!("encoder rejected frame {i} at tick {tick}"))?;
            encoder.progress();
            let frame = Frame {
                index: i,
                tick,
                pts: i,
                pending: false,
                interpolated: false,
                rgba: if settings.hdr() {
                    None
                } else {
                    Some(hash.clone())
                },
                p010: settings.hdr().then_some(hash),
                pose: item.pose,
            };
            serde_json::to_writer(&mut indices, &frame)?;
            indices.write_all(b"\n")?;
            if last_status.elapsed().as_millis() >= 500 || i == 0 {
                ensure!(!cancelled(job), "capture cancelled");
                indices.flush()?;
                status(job, id, "rendering", i + 1, s.frames)?;
                last_status = Instant::now();
            }
        }
        indices.flush()?;
        drop(raster);
        let seconds = rendering.elapsed().as_secs_f64();
        encoder.finish()?;
        json!({"pictureSeconds":seconds,"hostRasterBytes":settings.frame_bytes()})
    };
    let receipt: Receipt =
        line(&mut stream, 1024 * 1024).context("adapter did not finish the take")?;
    write_json(&job.join("receipt.json"), &receipt)?;
    ensure!(
        stream.fill_buf()?.is_empty(),
        "adapter wrote extra frames or output"
    );
    adapter.finish()?;
    ensure!(
        receipt.through == proof.through && receipt.digest == proof.digest,
        "replay mismatch at or before tick {}",
        proof.through
    );
    ensure!(
        digest(&replay_path)? == tape,
        "adapter modified the verified replay"
    );
    ensure!(
        source.audio || !receipt.expected_sound,
        "silent project reported expected audio"
    );
    status(job, id, "verifying", s.frames, s.frames)?;
    media::mux(job, s, settings)?;
    fs::remove_file(job.join(media::intermediate(s, settings)))?;
    let report = media::verify(job, "movie.tmp.mp4", settings, s, receipt.expected_sound)?;
    let preview_index = s.frames / 3;
    media::still(job, "movie.tmp.mp4", preview_index, "preview.png", settings)?;
    let mut files = std::collections::BTreeMap::new();
    for path in [
        "frames.jsonl",
        "replay.aion",
        "events.json",
        "presentation.json",
        "request.json",
        "receipt.json",
        "preview.png",
        "schedule.json",
    ] {
        files.insert(path.to_owned(), digest(&job.join(path))?);
    }
    if settings.hdr() {
        for name in ["heatmap.png", "luminance.json"] {
            files.insert(name.to_owned(), digest(&job.join(name))?);
        }
    }
    if s.samples > 0 {
        files.insert("audio.f32".into(), digest(&job.join("audio.f32"))?);
    }
    files.insert("movie.mp4".into(), digest(&job.join("movie.tmp.mp4"))?);
    timing["totalSeconds"] = json!(started.elapsed().as_secs_f64());
    let checks = json!({"media":report,"digest":proof.digest,"replay":true,"presentation":true,"gameplay":proof.gameplay,
        "timing":timing,
        "expectedSound":receipt.expected_sound,"previewIndex":preview_index});
    let mut result = json!({"ok":proof.gameplay!=Some(false),"id":id,"state":"complete","mode":settings.mode,"scene":settings.scene,
        "size":[settings.width,settings.height],"quality":settings.quality,"fps":settings.fps,"frames":s.frames,
        "ticks":[s.first,s.end],"roundedUp":s.rounded_up,"verified":{"media":true,"replay":true,"presentation":true,"gameplay":proof.gameplay},
        "movie":job.join("movie.mp4"),"manifest":job.join("manifest.json"),"preview":job.join("preview.png")});
    result["output"] = json!(settings.output);
    if settings.hdr() {
        result["heatmap"] = json!(job.join("heatmap.png"));
        result["luminance"] = json!(job.join("luminance.json"));
        result["maxCll"] = report["luminance"]["maxCll"].clone();
        result["maxFall"] = report["luminance"]["maxFall"].clone();
    }
    if live {
        result.as_object_mut().unwrap().remove("fps");
        result["drawFps"] = timing["observedFps"].clone();
        result["longIntervals"] = timing["longIntervals"].clone();
    }
    let manifest = ManifestOut {
        schema: 1,
        id: id.to_owned(),
        project: project.name.clone(),
        engine: project.build.into(),
        parent: req.parent.clone(),
        source,
        schedule,
        settings: settings.clone(),
        checks,
        files,
        result: result.clone(),
    };
    ensure!(!cancelled(job), "capture cancelled");
    write_json(&job.join("manifest.tmp.json"), &manifest)?;
    fs::rename(job.join("movie.tmp.mp4"), job.join("movie.mp4"))?;
    fs::rename(job.join("manifest.tmp.json"), job.join("manifest.json"))?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_unsealed_records() {
        for bad in [
            b"{}".as_slice(),
            b"{\"error\":\"no GPU\"}\n",
            b"1234567890\n",
        ] {
            assert!(line::<Value>(&mut &bad[..], 9).is_err());
        }
    }
}
