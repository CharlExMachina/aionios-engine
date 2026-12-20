use crate::{Entry, Host, Mode, Running, Shortcut};
use aion_core::world::Catalog;
use aion_recovery::{Path, Phase};
use aion_scene::{Assets, Command, Directory, Frame, Player, Status, Viewport};
use anyhow::{Context, Result, ensure};
use std::marker::PhantomData;

pub struct Interactive<R> {
    host: Host<R>,
    hidden: bool,
    dirty: bool,
    full: bool,
    base: u64,
    status: Status,
    recovery: Option<(u64, u64)>,
    opened: bool,
}

fn initial(epoch: u64) -> Status {
    Status {
        tick: 0,
        epoch,
        path: Path::Preferred,
        phase: Phase::Live,
        paused: false,
        changed: true,
        accepted: true,
        events: Vec::new(),
    }
}

impl<R> Interactive<R> {
    pub fn new(
        catalog: Catalog<Entry>,
        scene: Option<&str>,
        renderer: &str,
        build: &str,
        prepare: impl FnOnce(&mut dyn Running) -> Result<R>,
    ) -> Result<Self> {
        let host = Host::open(catalog, scene, Mode::Live, renderer, build, prepare)?;
        Ok(Self {
            host,
            hidden: false,
            dirty: true,
            full: true,
            base: 0,
            status: initial(0),
            recovery: None,
            opened: false,
        })
    }
    pub fn host(&self) -> &Host<R> {
        &self.host
    }
    pub fn host_mut(&mut self) -> &mut Host<R> {
        &mut self.host
    }
    pub fn status(&self) -> &Status {
        &self.status
    }
    pub fn switch(
        &mut self,
        id: &str,
        now: u64,
        prepare: impl FnOnce(&mut dyn Running) -> Result<R>,
    ) -> Result<Status> {
        ensure!(
            !self.hidden && self.status.phase == Phase::Live,
            "resume play before changing scenes"
        );
        let base = self
            .status
            .epoch
            .checked_add(1)
            .context("scene activation overflow")?;
        self.host.switch(id, Mode::Live, prepare)?;
        self.host.parts().0.start_clock(now);
        self.base = base;
        self.dirty = true;
        self.full = true;
        self.opened = true;
        self.recovery = None;
        self.status = initial(base);
        Ok(initial(base))
    }

    pub fn update(
        &mut self,
        mut command: Command,
        prepare: impl FnOnce(&mut dyn Running) -> Result<R>,
    ) -> Result<Status> {
        let denied = |s: &Status| Status {
            accepted: false,
            changed: false,
            events: vec![],
            ..*s
        };
        match &mut command {
            Command::FrameReady { epoch, tick }
                if self.hidden || self.recovery != Some((*epoch, *tick)) =>
            {
                return Ok(denied(&self.status));
            }
            Command::Resume { .. } | Command::Input { .. } if self.hidden => {
                return Ok(denied(&self.status));
            }
            Command::Lost { epoch, .. }
            | Command::FrameReady { epoch, .. }
            | Command::Resume { epoch, .. } => {
                if *epoch != self.status.epoch {
                    return Ok(denied(&self.status));
                }
                *epoch -= self.base;
            }
            Command::Advance(_) if self.hidden => {
                return Ok(Status {
                    changed: false,
                    events: vec![],
                    ..self.status
                });
            }
            Command::Suspend { .. } => {
                self.hidden = true;
                self.recovery = None;
            }
            Command::Focus(_) => {
                self.hidden = false;
                self.dirty = true;
            }
            _ => {}
        }
        let now = match &command {
            Command::Input { now, event } => event.time_us.min(*now),
            Command::Advance(now) => *now,
            _ => 0,
        };
        let advancing = matches!(command, Command::Advance(_));
        let (mut status, shortcut) = self.host.parts().0.update(command)?;
        if let Some(edge) = shortcut {
            let current = self.host.active().identity().scene.as_str();
            let entries = self.host.catalog().entries();
            let index = entries
                .iter()
                .position(|e| e.info().identity.scene.as_str() == current)
                .context("active scene missing")?;
            let next = if edge == Shortcut::Next {
                (index + 1) % entries.len()
            } else {
                index
            };
            let scene = entries[next].info().identity.scene.to_string();
            return self.switch(&scene, now, prepare);
        }
        if advancing
            && std::mem::take(&mut self.opened)
            && let Some(opened) = self.host.active().opened()
        {
            status.events.insert(0, opened);
        }
        status.epoch = self
            .base
            .checked_add(status.epoch)
            .context("surface epoch overflow")?;
        if self.status.epoch != status.epoch {
            self.full = true;
            self.recovery = None;
        }
        self.dirty |= status.changed;
        status.changed = self.dirty;
        self.status = Status {
            events: vec![],
            ..status
        };
        Ok(status)
    }

    pub fn frame(&mut self, mut viewport: Viewport) -> (Frame<'_>, &mut R) {
        if !self.hidden && self.status.phase == Phase::WaitingForFrame {
            self.recovery = Some((self.status.epoch, self.status.tick));
            self.full = true;
        }
        viewport.full |= std::mem::take(&mut self.full);
        self.dirty = false;
        let (active, resources) = self.host.parts();
        let mut frame = active.frame(viewport);
        frame.epoch = self.status.epoch;
        (frame, resources)
    }
}

pub trait Project {
    const BUILD: &'static str;
    fn catalog() -> Result<Catalog<Entry>>;
}

pub struct Browser<P> {
    game: Interactive<()>,
    project: PhantomData<P>,
}

impl<P: Project> Browser<P> {
    pub fn new(scene: Option<&str>) -> Result<Self> {
        Ok(Self {
            game: Interactive::new(P::catalog()?, scene, "webgl2", P::BUILD, |_| Ok(()))?,
            project: PhantomData,
        })
    }
    pub fn host(&self) -> &Host<()> {
        self.game.host()
    }
}

impl<P: Project> Default for Browser<P> {
    fn default() -> Self {
        Self::new(None).expect("default browser scene")
    }
}

impl<P: Project> Player for Browser<P> {
    fn assets(&self) -> Assets<'_> {
        self.host().active().assets()
    }
    fn frame(&mut self, viewport: Viewport) -> Frame<'_> {
        self.game.frame(viewport).0
    }
    fn update(&mut self, command: Command) -> Result<Status, String> {
        self.game
            .update(command, |_| Ok(()))
            .map_err(|e| format!("{e:#}"))
    }
    fn catalog(&self) -> Directory {
        let title = self.assets().title;
        Directory {
            title: aion_build::dev()
                .map_or_else(|| title.to_string(), |dev| aion_build::title(dev, title)),
            build: aion_build::dev().map(|dev| aion_build::label(dev, P::BUILD)),
            bank: aion_core::replay::hex(self.host().active().bank()),
            scenes: self
                .host()
                .catalog()
                .entries()
                .iter()
                .map(|e| (e.info().identity.scene.to_string(), e.info().title.clone()))
                .collect(),
            active: self.host().active().identity().scene.to_string(),
            recording: aion_build::dev().map(|_| self.host().recording()),
        }
    }
    fn open(&mut self, scene: &str, now: u64) -> Result<Status, String> {
        self.game
            .switch(scene, now, |_| Ok(()))
            .map_err(|e| format!("{e:#}"))
    }
    fn record(&mut self, begin: bool) -> Result<Vec<u8>, String> {
        let Some(_dev) = aion_build::dev() else {
            return Err("recording unavailable".into());
        };
        let host = self.game.host_mut();
        if begin {
            host.begin().map(|_| Vec::new())
        } else {
            host.finish(|take| take.encode())
        }
        .map_err(|e| format!("{e:#}"))
    }
}
