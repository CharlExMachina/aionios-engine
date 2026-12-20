use super::{
    Entry, RENDERER, Running,
    drive::{Server, record_to},
    hud::Overlay,
    send,
    speakers::Speakers,
};
use crate::Interactive;
#[cfg(target_os = "macos")]
use crate::metal::{SceneResources, SceneWindow};
use aion_build::Dev;
use aion_capture::take::Draw;
use aion_core::world::Catalog;
use aion_present::{Key, WindowEvent};
use aion_recovery::Phase;
use aion_scene::{Command, Input, Sample, Viewport};
#[cfg(target_os = "linux")]
use aion_vulkan::{SceneResources, SceneWindow};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{io, path::PathBuf, time::Instant};

struct Resources {
    gpu: SceneResources,
    hud: Overlay,
}

fn prepare(window: &mut SceneWindow, active: &mut dyn Running) -> Result<Resources> {
    let mut assets = active.assets();
    let hud = Overlay::add(&mut assets);
    let gpu = window.prepare(&assets)?;
    Ok(Resources { gpu, hud })
}

fn prepare_next(
    window: &mut SceneWindow,
    run: &mut dyn Running,
    origin: Instant,
) -> Result<Resources> {
    let resources = prepare(window, run)?;
    run.start_clock(origin.elapsed().as_micros() as u64);
    Ok(resources)
}

struct Controls {
    dev: Dev,
    server: Option<Server>,
    path: Option<PathBuf>,
    label: String,
}

impl Controls {
    fn new(dev: Dev, build: &str, path: Option<PathBuf>) -> Self {
        let server = Server::open()
            .map_err(|e| eprintln!("Remote control unavailable. {e:#}"))
            .ok();
        if server.is_some() {
            eprintln!(
                "Player session {}. Press F9 to start or stop recording.",
                std::process::id()
            );
        }
        Self {
            dev,
            server,
            path,
            label: aion_build::label(dev, build),
        }
    }
}

struct Live {
    scene: Interactive<Resources>,
    window: SceneWindow,
    audio: Option<Speakers>,
    controls: Option<Controls>,
    origin: Instant,
    full: bool,
}

impl Live {
    fn now(&self) -> u64 {
        self.origin.elapsed().as_micros() as u64
    }

    fn update(&mut self, command: Command) -> Result<()> {
        let previous = self.scene.host().generation();
        let status = self.scene.update(command, |run| {
            prepare_next(&mut self.window, run, self.origin)
        })?;
        if let Some(audio) = &mut self.audio {
            let active = self.scene.host().active();
            if self.scene.host().generation() != previous {
                audio.reset();
            }
            if let Err(e) = audio.commit(status.tick, active.identity().hz, &status.events) {
                eprintln!("Speaker output unavailable. {e:#}");
                self.audio = None;
            }
        }
        if self.scene.host().recording() && self.scene.host().active().truncated() {
            self.scene.host_mut().cancel();
            eprintln!("Recording exceeded the history limit. Press F9 to start a new take.");
        }
        Ok(())
    }

    fn stop(&mut self) -> Result<Value> {
        let controls = self.controls.as_mut().context("recording unavailable")?;
        let result = record_to(self.scene.host_mut(), controls.path.clone())?;
        controls.path = None;
        Ok(result)
    }

    fn control(&mut self, request: &Value) -> Result<Value> {
        let now = self.now();
        match request["op"].as_str().context("missing op")? {
            "start" => self.scene.host_mut().begin()?,
            "stop" => return self.stop(),
            "switch" | "restart" => {
                let scene = if request["op"] == "restart" {
                    self.scene.host().active().identity().scene.to_string()
                } else {
                    request["scene"]
                        .as_str()
                        .context("missing scene")?
                        .to_owned()
                };
                self.scene.switch(&scene, now, |run| {
                    prepare_next(&mut self.window, run, self.origin)
                })?;
                if let Some(audio) = &mut self.audio {
                    audio.reset();
                }
            }
            "state" | "quit" => {}
            other => bail!("unknown window control {other}"),
        }
        let host = self.scene.host();
        Ok(
            json!({"ok":true,"tick":host.active().tick(),"scene":host.active().identity().scene,
            "state":if host.recording(){"recording"}else{"playing"},"paused":self.scene.status().paused}),
        )
    }

    fn poll(&mut self) -> Result<bool> {
        let external = self
            .controls
            .as_ref()
            .and_then(|c| c.server.as_ref())
            .map(Server::fd);
        let events = self.window.wait(external)?;
        if self.scene.host().recording()
            && let Some(controls) = &self.controls
        {
            for time in self.window.feedback(controls.dev) {
                self.scene.host_mut().parts().0.feedback(time);
            }
        }
        if let Some(server) = self.controls.as_mut().and_then(|c| c.server.as_mut()) {
            match server.receive() {
                Ok(Some((mut client, request))) => {
                    let result = self
                        .control(&request)
                        .unwrap_or_else(|e| json!({"ok":false,"error":format!("{e:#}")}));
                    if let Err(e) = send(&mut client, &result) {
                        eprintln!("Reply failed. {e:#}");
                    }
                    if request["op"] == "quit" {
                        return Ok(false);
                    }
                }
                Err(e) => eprintln!("Control connection failed. {e:#}"),
                Ok(None) => {}
            }
        }
        for event in events {
            let now = self.now();
            let command = match event {
                WindowEvent::Quit => return Ok(false),
                WindowEvent::Focus(true) => Command::Focus(now),
                WindowEvent::Focus(false) => Command::Suspend { now, time_us: now },
                WindowEvent::Key {
                    key: Key::F9,
                    down: true,
                    repeat: false,
                    ..
                } if self.controls.is_some() => {
                    if self.scene.host().recording() {
                        match self.stop() {
                            Ok(value) => send(&mut io::stdout().lock(), &value)?,
                            Err(e) => eprintln!("Cannot save recording. {e:#}"),
                        }
                    } else if let Err(e) = self.scene.host_mut().begin() {
                        eprintln!("Cannot record. {e:#}");
                    }
                    continue;
                }
                WindowEvent::Key {
                    key,
                    down,
                    repeat: false,
                    ..
                } => Command::Input {
                    now,
                    event: Sample {
                        time_us: now,
                        input: Input::Key {
                            code: key.code().into(),
                            down,
                            cancel: false,
                        },
                    },
                },
                _ => continue,
            };
            self.update(command)?;
        }
        self.update(Command::Advance(self.now()))?;
        if self.window.ready() {
            self.paint()?;
        }
        Ok(true)
    }

    fn paint(&mut self) -> Result<()> {
        let (width, height) = self.window.size();
        let recording = self.scene.host().recording();
        let badge = self.controls.as_ref().map(|controls| {
            if recording {
                format!("REC · {}", controls.label)
            } else {
                controls.label.clone()
            }
        });
        let track = recording && !self.scene.host().active().truncated();
        let (mut frame, resources) = self.scene.frame(Viewport {
            width,
            height,
            top: 0.,
            bottom: 0.,
            full: self.full,
        });
        resources
            .hud
            .paint(&mut frame, (width, height), badge.as_deref());
        let (epoch, tick) = (frame.epoch, frame.tick);
        let submitted_us = self.origin.elapsed().as_micros() as u64;
        self.full = !self.window.present(&mut resources.gpu, &frame)?;
        if !self.full {
            if track
                && tick != 0
                && let Some(controls) = &self.controls
            {
                let through = self.now();
                self.scene.host_mut().parts().0.draw(
                    Draw::submitted(
                        self.window.last_submission(controls.dev),
                        tick,
                        submitted_us,
                    ),
                    through,
                );
            }
            if self.scene.status().phase == Phase::WaitingForFrame {
                self.update(Command::FrameReady { epoch, tick })?;
            }
            if self.scene.status().phase == Phase::WaitingForResume {
                self.update(Command::Resume {
                    epoch,
                    now: self.now(),
                })?;
            }
        }
        Ok(())
    }

    fn recover(&mut self, error: anyhow::Error) -> Result<()> {
        #[cfg(target_os = "linux")]
        let lost = matches!(
            error.downcast_ref::<aion_vulkan::Error>(),
            Some(aion_vulkan::Error::DeviceLost | aion_vulkan::Error::SurfaceLost)
        );
        #[cfg(target_os = "macos")]
        let lost = self.window.device_lost();
        if !lost {
            return Err(error);
        }
        let epoch = self.scene.status().epoch;
        self.update(Command::Lost {
            epoch,
            now: self.now(),
        })?;
        ensure!(
            self.scene.status().phase == Phase::WaitingForFrame,
            "graphics device unavailable. {error:#}"
        );
        eprintln!(
            "Restoring the scene at tick {}. {error:#}",
            self.scene.status().tick
        );
        let (active, resources) = self.scene.host_mut().parts();
        *resources = prepare(&mut self.window, active)?;
        self.full = true;
        Ok(())
    }
}

pub(super) fn play(
    catalog: Catalog<Entry>,
    scene: Option<&str>,
    build: &str,
    dev: Option<(Dev, Option<PathBuf>)>,
) -> Result<()> {
    let target = catalog.target().to_string();
    let mut window = None;
    let scene = Interactive::new(catalog, scene, RENDERER, build, |active| {
        let display = SceneWindow::open(&target, active.assets().title, (1280, 720))?;
        prepare(window.insert(display), active)
    })?;
    let window = window.expect("prepared scene window");
    let audio = Speakers::open()
        .map_err(|e| eprintln!("Speaker output unavailable. {e:#}"))
        .ok();
    let controls = dev.map(|(dev, path)| Controls::new(dev, build, path));
    let mut live = Live {
        scene,
        window,
        audio,
        controls,
        origin: Instant::now(),
        full: true,
    };
    live.update(Command::Advance(0))?;
    let result = loop {
        match live.poll() {
            Ok(true) => {}
            Ok(false) => break Ok(()),
            Err(error) => {
                if let Err(e) = live.recover(error) {
                    break Err(e);
                }
            }
        }
    };
    if live.scene.host().recording() {
        let value = live.stop()?;
        send(&mut io::stdout().lock(), &value)?;
    }
    result
}
