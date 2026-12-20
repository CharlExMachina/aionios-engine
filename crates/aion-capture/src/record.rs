use crate::{
    hdr, media,
    process::Workers,
    project::{ManifestOut, Project, Request, digest, write_json},
    protocol::{Picture, Receipt, Render, Sampling},
    timeline::{Frame, Schedule, Source},
};
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::{BufRead, BufReader, BufWriter, Read, Write},
    path::Path,
    time::Instant,
};

pub(crate) fn line<T: for<'a> Deserialize<'a>>(
    stream: &mut impl BufRead,
    limit: usize,
) -> Result<T> {
    let mut buf = Vec::with_capacity(limit.min(2048));
    stream.take(limit as u64 + 1).read_until(b'\n', &mut buf)?;
    ensure!(
        buf.len() <= limit && buf.last() == Some(&b'\n'),
        "player exited early or sent an oversized record"
    );
    let value: Value = serde_json::from_slice(&buf)
        .context("expected JSON on player stdout. Send diagnostics to stderr")?;
    if let Some(error) = value.get("error").and_then(|e| e.as_str()) {
        bail!("player: {error}")
    }
    Ok(serde_json::from_value(value)?)
}
pub(crate) const OWNER: &str = "owner.lock";
fn status(job: &Path, id: &str, phase: &str, n: u64, total: u64) -> Result<()> {
    write_json(
        &job.join("status.json"),
        &json!({"id":id,"state":"running","pid":std::process::id(),"phase":phase,"frames":n,"total":total}),
    )
}
pub fn capture(w: &Workers, project: &Project, mut req: Request) -> Result<Value> {
    let (id, job) = project.new_job()?;
    let owner = File::create(job.join(OWNER))?;
    owner.lock()?;
    status(&job, &id, "preparing", 0, 0)?;
    eprintln!("capture {id} · {}", job.display());
    let attempt =
        hdr::negotiate(w, &job, &mut req.settings).and_then(|()| run(w, project, &req, &id, &job));
    match attempt {
        Ok(value) => {
            write_json(&job.join("status.json"), &value)?;
            Ok(value)
        }
        Err(error) => {
            let state = if w.cancelled() { "cancelled" } else { "failed" };
            for file in [
                "movie.tmp.mp4",
                "movie.tmp.mp4.stamp",
                "pictures.tmp.mp4",
                "packets.tmp",
            ] {
                let _ = fs::remove_file(job.join(file));
            }
            let reason = if state == "cancelled" {
                "Capture cancelled".to_owned()
            } else {
                format!("{error:#}").chars().take(640).collect::<String>()
            };
            let take = job.join("take.aion");
            let saved = take.is_file().then_some(take);
            let result = json!({"ok":false,"state":state,"id":id,"directory":job,"take":saved,"error":reason});
            let _ = write_json(&job.join("status.json"), &result);
            Ok(result)
        }
    }
}

fn run(w: &Workers, project: &Project, req: &Request, id: &str, job: &Path) -> Result<Value> {
    let started = Instant::now();
    let settings = &req.settings;
    let mut cmd = project.player.command(&project.root, "render");
    let mut player = w.spawn(&mut cmd, true, true)?;
    let mut stream = BufReader::with_capacity(65536, player.output.take().unwrap());
    let request = Render {
        directory: job.to_path_buf(),
        settings: settings.clone(),
        take: req.take.clone(),
        input: req.input.clone(),
    };
    write_json(&job.join("request.json"), &request)?;
    player.send(&request)?;
    let source: Source = line(&mut stream, 1024 * 1024).context("opening scene history")?;
    let replay_path = job.join("take.aion");
    let take = crate::project::take_file(&replay_path)?;
    let canonical = take.source(source.audio);
    ensure!(
        source.first == canonical.first
            && source.end == canonical.end
            && source.hz == canonical.hz
            && source.identity == canonical.identity,
        "player timeline differs from the sealed take"
    );
    let tape = digest(&replay_path)?;
    if let Some(input) = &req.take {
        ensure!(digest(input)? == tape, "render changed the selected take");
    }
    let observed = settings.fps.is_none();
    let draws = observed.then(|| take.observation()).transpose()?;
    if let (Some(reported), Some(expected)) = (&source.observed, &draws) {
        ensure!(
            reported.frames == expected.points.len() as u64
                && reported.duration_us == expected.duration_us,
            "player timing differs from sealed draw history"
        );
    }
    ensure!(
        source.observed.is_some() == observed,
        "player used the wrong clock"
    );
    let schedule = match settings.fps {
        Some(fps) => Schedule::new(&source, fps, req.range)?,
        None => Schedule::observed(&source)?,
    };
    let s = &schedule;
    write_json(&job.join("schedule.json"), s)?;
    status(job, id, "starting", 0, s.frames)?;
    player.send(s)?;
    drop(player.input.take());
    let events: Vec<_> = take
        .events()
        .into_iter()
        .filter(|e| (s.first..s.end).contains(&e.tick))
        .collect();
    write_json(&job.join("events.json"), &events)?;

    let mut encoder = media::encoder(w, job, settings, s)?;
    let mut source_samples = settings
        .hdr()
        .then(|| File::create(job.join("source.jsonl")).map(BufWriter::new))
        .transpose()?;
    let mut indices = BufWriter::new(File::create(job.join("frames.jsonl"))?);
    let mut raster = vec![0u8; settings.frame_bytes()?];
    let rendering = Instant::now();
    let mut counts = [0u64; 3];
    let mut frames = Vec::with_capacity(s.frames as usize);
    let format = if settings.hdr() { "p010le" } else { "rgba" };
    for i in 0..s.frames {
        let item: Picture =
            line(&mut stream, 65536).with_context(|| format!("missing frame {i}"))?;
        ensure!(
            item.index == i
                && item.bytes == raster.len()
                && item.format == format
                && (s.first..s.end).contains(&item.tick)
                && match &draws {
                    Some(draws) => draws.points.get(i as usize) == Some(&(item.tick, item.pts)),
                    None => s.tick(i) == Some(item.tick) && item.pts == i,
                },
            "incorrect frame sequence, tick, format or plane size at frame {i}"
        );
        ensure!(
            !settings.exact || item.sample == Sampling::Exact,
            "frame {i} needs interpolation or a hold. Omit --exact or choose a tick-aligned frame rate"
        );
        counts[match item.sample {
            Sampling::Exact => 0,
            Sampling::Interpolated => 1,
            Sampling::Held => 2,
        }] += 1;
        stream
            .read_exact(&mut raster)
            .with_context(|| format!("short raster frame {i} at tick {}", item.tick))?;
        if settings.hdr() {
            hdr::validate_p010(&raster)?;
            let linear = item.linear.context("missing linear HDR reference")?;
            ensure!(linear.index == i, "wrong linear reference frame");
            linear.check_plane(&raster, settings.width, settings.height)?;
            let sink = source_samples.as_mut().context("missing reference sink")?;
            serde_json::to_writer(&mut *sink, &linear)?;
            sink.write_all(b"\n")?;
        }
        let hash = blake3::hash(&raster).to_hex().to_string();
        ensure!(hash == item.hash, "picture digest mismatch at frame {i}");
        encoder
            .input
            .as_mut()
            .unwrap()
            .write_all(&raster)
            .with_context(|| format!("encoder rejected frame {i}"))?;
        let frame = Frame {
            index: i,
            tick: item.tick,
            pts: item.pts,
            pending: false,
            interpolated: item.sample == Sampling::Interpolated,
            held: item.sample == Sampling::Held,
            rgba: (!settings.hdr()).then(|| hash.clone()),
            p010: settings.hdr().then_some(hash),
            pose: item.pose,
        };
        serde_json::to_writer(&mut indices, &frame)?;
        indices.write_all(b"\n")?;
        frames.push(frame);
        if i.is_multiple_of(60) {
            indices.flush()?;
            status(job, id, "rendering", i + 1, s.frames)?;
        }
    }
    indices.flush()?;
    if let Some(mut sink) = source_samples {
        sink.flush()?;
    }
    s.validate(&frames)?;
    drop(raster);
    encoder.finish()?;
    let mut timing = if observed {
        crate::timeline::statistics(&frames, s.hz)
    } else {
        json!({})
    };
    timing["pictureSeconds"] = json!(rendering.elapsed().as_secs_f64());
    timing["hostRasterBytes"] = json!(settings.frame_bytes()?);
    let sampling = json!({"exact":counts[0],"interpolated":counts[1],"held":counts[2]});
    timing["sampling"] = sampling.clone();
    let receipt: Receipt =
        line(&mut stream, 1024 * 1024).context("player did not finish the take")?;
    write_json(&job.join("receipt.json"), &receipt)?;
    ensure!(
        stream.fill_buf()?.is_empty(),
        "player wrote extra frames or output"
    );
    player.finish()?;
    receipt.check(&take, settings, s)?;
    if req.range.end == Some(s.end) {
        ensure!(
            req.expected_end_digest.as_deref() == Some(&receipt.digest),
            "gameplay digest changed at parent end"
        );
    }
    write_json(&job.join("presentation.json"), &receipt.presentation)?;
    ensure!(
        digest(&replay_path)? == tape,
        "player modified the verified replay"
    );
    ensure!(
        source.audio || !receipt.expected_sound,
        "silent project reported expected audio"
    );
    status(job, id, "verifying", s.frames, s.frames)?;
    media::mux(w, job, s, settings)?;
    fs::remove_file(job.join(media::INTERMEDIATE))?;
    let report = media::verify(w, job, "movie.tmp.mp4", settings, s, receipt.expected_sound)?;
    let preview_index = s.frames / 3;
    media::still(
        w,
        job,
        "movie.tmp.mp4",
        preview_index,
        "preview.png",
        settings,
    )?;
    let mut files = std::collections::BTreeMap::new();
    for path in [
        "frames.jsonl",
        "take.aion",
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
        for name in ["heatmap.png", "luminance.json", "source.jsonl"] {
            files.insert(name.to_owned(), digest(&job.join(name))?);
        }
    }
    if s.samples > 0 {
        files.insert("audio.f32".into(), digest(&job.join("audio.f32"))?);
    }
    files.insert("movie.mp4".into(), digest(&job.join("movie.tmp.mp4"))?);
    timing["totalSeconds"] = json!(started.elapsed().as_secs_f64());
    let checks = json!({"media":report,"digest":receipt.digest,"replay":true,"presentation":true,"gameplay":receipt.gameplay,
        "timing":timing,
        "expectedSound":receipt.expected_sound,"previewIndex":preview_index});
    let mut result = json!({"ok":receipt.gameplay!=Some(false),"id":id,"state":"complete","take":replay_path,"renderer":settings.renderer,"next":format!("aionios capture verify {id}"),"sampling":sampling,"audioSamples":s.samples,"hud":settings.hud,"scene":settings.scene,
        "size":[settings.width,settings.height],"quality":settings.quality,"fps":settings.fps,"frames":s.frames,
        "ticks":[s.first,s.end],"roundedUp":s.rounded_up,"verified":{"media":true,"replay":true,"presentation":true,"gameplay":receipt.gameplay},
        "movie":job.join("movie.mp4"),"manifest":job.join("manifest.json"),"preview":job.join("preview.png"),"output":settings.output});
    if settings.hdr() {
        result["signalValid"] = report["signalValid"].clone();
        result["sourceMatched"] = report["sourceMatched"].clone();
        result["rangeDemonstrated"] = report["rangeDemonstrated"].clone();
        result["heatmap"] = json!(job.join("heatmap.png"));
        result["luminance"] = json!(job.join("luminance.json"));
        result["maxCll"] = report["luminance"]["maxCll"].clone();
        result["maxFall"] = report["luminance"]["maxFall"].clone();
    }
    if observed {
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
    ensure!(!w.cancelled(), "capture cancelled");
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
