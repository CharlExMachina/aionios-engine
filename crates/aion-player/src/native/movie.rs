use super::{
    Catalog, Dev, Entry, Mode, RENDERER, Surface, drive, load, picture::Picture, read, save, send,
};
use crate::Running;
use aion_capture::{
    protocol::{self, Receipt, Render, Sampling, Settings},
    source::Samples,
    take::{DrawLog, History, Position, Take},
    timeline::{Moment, Observation, Schedule},
};
use aion_core::replay::hex;
use anyhow::{Context, Result, ensure};

use std::{
    fs::File,
    io::{self, BufWriter, Write},
};

#[derive(Clone, Copy)]
struct Sample {
    index: u64,
    pts: u64,
    tick: u64,
    at: Position,
}

impl Sample {
    fn plan(take: &Take, s: &Schedule, log: Option<&DrawLog>) -> Result<Vec<Self>> {
        (0..s.frames)
            .map(|index| {
                let (point, pts) = match log {
                    Some(log) => {
                        let (tick, pts) = log.points[index as usize];
                        (
                            Moment {
                                tick,
                                fraction: 0,
                                denominator: 1,
                            },
                            pts,
                        )
                    }
                    None => (s.moment(index).context("invalid picture time")?, index),
                };
                Ok(Self {
                    index,
                    pts,
                    tick: point.tick,
                    at: take.position(point)?,
                })
            })
            .collect()
    }
}

struct Film<'a, W> {
    dev: Dev,
    settings: &'a Settings,
    output: W,
    frames: &'a [Sample],
}

impl<W: Write> Film<'_, W> {
    fn emit(&mut self, gpu: &mut Surface, picture: &Picture, sample: Sampling) -> Result<()> {
        let f = self.frames.first().context("missing frame")?;
        let s = self.settings;
        ensure!(
            !s.exact || sample == Sampling::Exact,
            "frame {} is between ticks. Omit --exact or choose a tick-aligned rate",
            f.index
        );
        let pixels = gpu.render(picture, true)?;
        let linear = s
            .hdr()
            .then(|| Samples::linear(f.index, &pixels, s.width, s.height))
            .transpose()?;
        let bytes = s.format().pack(&pixels, s.width, s.height)?;
        let header = protocol::Picture {
            index: f.index,
            pts: f.pts,
            tick: f.tick,
            bytes: bytes.len(),
            format: if s.hdr() { "p010le" } else { "rgba" }.into(),
            hash: blake3::hash(&bytes).to_hex().to_string(),
            pose: Some(picture.pose()?),
            sample,
            linear,
        };
        send(&mut self.output, &header)?;
        self.output.write_all(&bytes)?;
        self.frames = &self.frames[1..];
        Ok(())
    }

    fn segment(
        &mut self,
        run: &mut dyn Running,
        part: usize,
        last: u64,
        history: &History,
    ) -> Result<()> {
        let s = self.settings;
        let has_frame = |frames: &[Sample], tick| {
            frames
                .first()
                .is_some_and(|f| f.at.segment == part && f.at.local.tick == tick)
        };
        let mut gpu = None;
        let mut previous: Option<Picture> = None;
        while run.tick() < last {
            run.step(&[])?;
            let tick = run.tick();
            if previous.is_none() && !has_frame(self.frames, tick) {
                continue;
            }
            if gpu.is_none() {
                gpu = Some(Surface::new(
                    self.dev,
                    run,
                    s.width,
                    s.height,
                    s.fit == "pad",
                    s.hud,
                )?);
            }
            let surface = gpu.as_mut().context("cannot open scene surface")?;
            let mut current = surface.freeze(run);
            current.direct(history);
            if let Some(before) = previous.take() {
                while has_frame(self.frames, tick - 1) {
                    let moment = self.frames[0].at.local;
                    let weight = moment.fraction as f32 / moment.denominator as f32;
                    if !run.cut()
                        && let Some(blend) = before.blend(&current, weight)
                    {
                        self.emit(surface, &blend, Sampling::Interpolated)?;
                    } else {
                        self.emit(surface, &before, Sampling::Held)?;
                    }
                }
            }
            while has_frame(self.frames, tick) {
                if self.frames[0].at.local.fraction == 0 {
                    self.emit(surface, &current, Sampling::Exact)?;
                } else if tick == last {
                    self.emit(surface, &current, Sampling::Held)?;
                } else {
                    previous = Some(current);
                    break;
                }
            }
        }
        ensure!(
            self.frames
                .first()
                .is_none_or(|frame| frame.at.segment > part),
            "unrendered picture in segment {part}"
        );
        Ok(())
    }
}

fn point(tick: u64) -> Moment {
    Moment {
        tick,
        fraction: 0,
        denominator: 1,
    }
}

pub(super) fn render(dev: Dev, catalog: &Catalog<Entry>, build: &str) -> Result<()> {
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let req: Render = read(&mut input)?;
    let settings = &req.settings;
    settings.validate()?;
    ensure!(settings.quality == "max", "unknown scene quality");
    ensure!(
        settings.renderer == RENDERER,
        "renderer differs from selected player"
    );
    let path = req.directory.join("take.aion");
    let take = match req.take {
        Some(ref file) => {
            ensure!(
                req.input.is_none(),
                "take already contains accepted commands"
            );
            let take = load(file)?;
            let mut copy = File::create_new(&path)?;
            io::copy(&mut File::open(file)?, &mut copy)?;
            copy.sync_all()?;
            take
        }
        None => {
            let take = drive::demo(dev, catalog, &settings.scene, req.input.as_deref(), build)?;
            save(&take, &path)?;
            take
        }
    };
    ensure!(
        take.segments()[0].identity().scene.as_str() == settings.scene,
        "scene differs from the selected take"
    );
    let mut source = take.source(true);
    let log = settings
        .fps
        .is_none()
        .then(|| take.observation())
        .transpose()?;
    if let Some(log) = &log {
        source.observed = Some(Observation {
            frames: log.points.len() as u64,
            duration_us: log.duration_us,
        });
    }
    send(&mut output, &source)?;
    let schedule: Schedule = read(&mut input)?;
    let s = &schedule;
    s.check_source(&source, settings.fps)?;
    let frames = Sample::plan(&take, s, log.as_ref())?;
    let mut film = Film {
        dev,
        settings,
        output: &mut output,
        frames: &frames,
    };
    let end = take.position(point(s.end - 1))?;
    let mut parts = Vec::new();
    let mut digest = String::new();
    let mut gameplay = None;
    for (index, segment) in take.segments().iter().enumerate().take(end.segment + 1) {
        let id = segment.identity();
        let entry = catalog.resolve(Some(id.scene.as_str()))?;
        let mut run = entry.open(Mode::Replay(segment.recording()))?;
        let original = segment.appearance();
        let matched = original.digest == run.appearance();
        ensure!(
            matched || settings.restyle,
            "appearance changed for {}. Restore the original assets or use --restyle",
            id.scene
        );
        let last = if index == end.segment {
            end.local.tick
        } else {
            segment.end() - 1
        };
        film.segment(run.as_mut(), index, last, segment.history())?;
        let expected = segment
            .history()
            .events
            .iter()
            .take_while(|e| e.tick <= last)
            .collect::<Vec<_>>();
        ensure!(
            serde_json::to_value(&run.history().events)? == serde_json::to_value(expected)?,
            "event history differs for {}",
            id.scene
        );
        digest = hex(run.digest());
        if let Some(outcome) = run.outcome() {
            gameplay = Some(gameplay.unwrap_or(true) && outcome);
        }
        parts.push(protocol::RenderedScene {
            scene: id.scene.to_string(),
            tick: last,
            digest: digest.clone(),
            appearance: hex(run.appearance()),
            recorded_appearance: hex(original.digest),
            appearance_matched: matched,
            recorded_renderer: original.renderer.clone(),
            renderer_changed: original.renderer != RENDERER,
            recorded_build: original.build.clone(),
            outcome: run.outcome(),
        });
    }
    ensure!(film.frames.is_empty(), "missing scheduled frames");
    let expected_sound = if s.samples > 0 {
        let sink = BufWriter::new(File::create_new(req.directory.join("audio.f32"))?);
        crate::audio::render(&take, s, log.as_ref(), sink)?
    } else {
        false
    };
    let observation = log.map(|v| protocol::Timing {
        clock: "submitted".into(),
        unconfirmed: v.unconfirmed,
        discarded: v.discarded,
    });
    send(
        &mut output,
        &Receipt {
            through: s.end - 1,
            digest,
            expected_sound,
            gameplay,
            presentation: protocol::Presentation {
                segments: parts,
                renderer: RENDERER.into(),
                build: build.into(),
                restyle: settings.restyle,
                observation,
                fit: settings.fit.clone(),
                hud: settings.hud,
                quality: settings.quality.clone(),
            },
        },
    )
}
