use crate::{Bindings, Presenter, Shortcut};
use aion_capture::{
    protocol::Playable,
    take::{Action, Appearance, History, Journal, Marker, PresentTime, Segment},
    timeline::Event,
};
use aion_core::{
    replay::{Digest, Envelope, Playback, Tape, hex},
    world::{self, Identity, Scene},
};
use aion_scene::{Assets, Command, Frame, Input, Role, Status, Texture, Viewport};
use aion_session::{Commands, Config, Controls, Hooks, Mapper, Pause, Refused, Session, Timed};
use anyhow::{Context, Result, bail, ensure};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

#[derive(Clone, Copy)]
pub enum Mode<'a> {
    Live,
    Demo,
    Replay(&'a [u8]),
}

pub trait Running {
    fn identity(&self) -> &Identity;
    fn tick(&self) -> u64;
    fn update(&mut self, command: Command) -> Result<(Status, Option<Shortcut>)>;
    fn start_clock(&mut self, now: u64);
    fn opened(&self) -> Option<aion_scene::Event>;
    fn digest(&self) -> Digest;
    fn state(&self) -> Result<Value>;
    fn assets(&self) -> Assets<'_>;
    fn frame(&mut self, viewport: Viewport) -> Frame<'_>;
    fn input(&mut self, event: Input) -> Result<()>;
    fn step(&mut self, commands: &[Value]) -> Result<()>;
    fn events(&self) -> &[aion_scene::Event];
    fn history(&self) -> &History;
    fn mark(&mut self, action: Action);
    fn draw(&mut self, draw: aion_capture::take::Draw, through_us: u64);
    fn feedback(&mut self, time: PresentTime);
    fn seal(&self, renderer: &str, build: &str) -> Result<Segment>;
    fn truncated(&self) -> bool;
    fn begin(&mut self) -> Result<()>;
    fn appearance(&self) -> Digest;
    fn bank(&self) -> Digest;
    fn cut(&self) -> bool;
    fn outcome(&self) -> Option<bool>;
}

type Seek = dyn Fn(&[u8], u64) -> Result<Value>;

type Open = dyn Fn(Mode<'_>) -> Result<Box<dyn Running>>;

pub struct Entry {
    info: Playable,
    open: Box<Open>,
    seek: Box<Seek>,
}

impl world::Entry for Entry {
    fn identity(&self) -> &Identity {
        &self.info.identity
    }
}

impl Entry {
    pub fn new<G, V>(
        scene: Scene<G>,
        title: impl Into<String>,
        initial: G::State,
        demo: Option<Tape<G::Command>>,
        view: impl Fn(&Scene<G>, &G::State) -> Result<V> + 'static,
    ) -> Self
    where
        G: Controls<State: DeserializeOwned, Command: DeserializeOwned> + 'static,
        V: Presenter<G> + 'static,
    {
        let info = Playable {
            identity: scene.identity().clone(),
            title: title.into(),
            demo_ticks: demo.as_ref().map(Tape::ticks),
        };
        let route = scene.clone();
        let seek = Box::new(move |bytes: &[u8], tick: u64| {
            let recording = Envelope::open(bytes)?.decode(&route)?;
            let from = tick.saturating_sub(1).max(recording.start());
            let restored = recording.replay(&route, from, tick)?;
            let checkpoint = recording
                .checkpoints()
                .take_while(|&n| n <= from)
                .last()
                .unwrap_or(recording.start());
            Ok(
                json!({"scene":route.identity().scene,"tick":tick,"checkpoint":checkpoint,"state":restored.state(),"events":restored.events(),"digest":hex(recording.digest(tick).context("missing tick digest")?)}),
            )
        });
        let open = Box::new(move |mode: Mode<'_>| -> Result<Box<dyn Running>> {
            let playback = match mode {
                Mode::Replay(bytes) => Some(
                    Envelope::open(bytes)?
                        .decode(&scene)?
                        .into_playback(&scene)?,
                ),
                _ => None,
            };
            let start = playback.as_ref().map_or(&initial, |p| p.runtime().state());
            let presenter = view(&scene, start)?;
            let bank = bank(&presenter.assets());
            let appearance = aion_core::world::fingerprint(&(bank, presenter.appearance()))?;
            let display = Display {
                presenter,
                events: Vec::new(),
                journal: Journal::default(),
            };
            let source = if let Some(play) = playback {
                Source::Playback(Box::new(play), Box::new(display))
            } else {
                let script = if matches!(mode, Mode::Demo) {
                    Some(
                        demo.as_ref()
                            .with_context(|| {
                                format!(
                                    "scene {} has no demo. Use live input or a command stream",
                                    scene.identity().scene
                                )
                            })?
                            .clone(),
                    )
                } else {
                    None
                };
                let input = Timed::new(display.presenter.bindings());
                Source::Session(
                    Box::new(Session::new(
                        scene.clone(),
                        initial.clone(),
                        0,
                        Config::of::<G>(),
                        input,
                        display,
                    )?),
                    script,
                )
            };
            Ok(Box::new(Run {
                source,
                appearance,
                bank,
            }))
        });
        Self { info, open, seek }
    }

    pub fn seek(&self, bytes: &[u8], tick: u64) -> Result<Value> {
        (self.seek)(bytes, tick)
    }

    pub fn info(&self) -> &Playable {
        &self.info
    }

    pub fn open(&self, mode: Mode<'_>) -> Result<Box<dyn Running>> {
        (self.open)(mode)
    }
}

fn bank(assets: &Assets<'_>) -> Digest {
    let mut hash = blake3::Hasher::new();
    let mut field = |data: &[u8]| {
        hash.update(&(data.len() as u64).to_le_bytes());
        hash.update(data);
    };
    field(b"aion-scene/linear-709/1");
    field(assets.title.as_bytes());
    field(&serde_json::to_vec(assets.controls).expect("input labels"));
    for texture in &assets.textures {
        field(match texture {
            Texture::Png(data) | Texture::Jpeg(data) => data,
        });
    }
    for mesh in assets.meshes {
        field(&(mesh.texture.map_or(0, |index| index as u64 + 1)).to_le_bytes());
        field(&(mesh.vertices.len() as u64).to_le_bytes());
        for vertex in &mesh.vertices {
            for value in vertex
                .position
                .into_iter()
                .chain(vertex.normal)
                .chain(vertex.uv)
            {
                field(&value.to_le_bytes());
            }
            field(&vertex.tint);
        }
        field(&(mesh.indices.len() as u64).to_le_bytes());
        for index in &mesh.indices {
            field(&index.to_le_bytes());
        }
        if let Some(skin) = &mesh.skin {
            field(&(skin.joints as u64).to_le_bytes());
            for influence in &skin.influences {
                field(&influence.joints);
                for weight in influence.weights {
                    field(&weight.to_le_bytes());
                }
            }
        }
    }
    *hash.finalize().as_bytes()
}

struct Display<V> {
    presenter: V,
    events: Vec<aion_scene::Event>,
    journal: Journal,
}

impl<G: Controls, V: Presenter<G>> Hooks<G> for Display<V> {
    fn committed(&mut self, tick: u64, state: &G::State, events: &[G::Event], _: bool) {
        self.presenter.committed(tick, state, events);
        for event in events {
            let cue = self.presenter.describe(tick, event);
            if aion_build::dev().is_some() && self.journal.failure().is_none() {
                let result = (|| -> Result<()> {
                    self.journal.event(Event {
                        tick,
                        name: cue.name.to_owned(),
                        data: json!({"target":cue.target,"event":serde_json::to_value(event)?}),
                    });
                    if !cue.tones.is_empty() {
                        self.journal.marker(Marker {
                            tick,
                            action: Action::Audio {
                                cue: serde_json::to_value(&cue.tones)?,
                            },
                        });
                    }
                    Ok(())
                })();
                if let Err(error) = result {
                    self.journal.fail(error);
                }
            }
            self.events.push(cue);
        }
    }
}

type Live<G, V> = Session<G, Timed<<V as Presenter<G>>::Bindings, 256, 17>, Display<V>>;

enum Source<G: Controls + 'static, V: Presenter<G>> {
    Session(Box<Live<G, V>>, Option<Tape<G::Command>>),
    Playback(Box<Playback<'static, G>>, Box<Display<V>>),
}

struct Run<G: Controls + 'static, V: Presenter<G>> {
    source: Source<G, V>,
    appearance: Digest,
    bank: Digest,
}

impl<G: Controls, V: Presenter<G>> Run<G, V> {
    fn display(&self) -> &Display<V> {
        match &self.source {
            Source::Session(s, _) => s.hooks(),
            Source::Playback(_, v) => v,
        }
    }
    fn display_mut(&mut self) -> &mut Display<V> {
        match &mut self.source {
            Source::Session(s, _) => s.hooks_mut().expect("active presenter"),
            Source::Playback(_, v) => v,
        }
    }
    fn live(&mut self) -> Result<&mut Live<G, V>> {
        match &mut self.source {
            Source::Session(s, None) => Ok(s),
            _ => bail!("scripted play cannot accept live input"),
        }
    }
}

impl<G: Controls<Command: DeserializeOwned>, V: Presenter<G>> Running for Run<G, V> {
    fn identity(&self) -> &Identity {
        match &self.source {
            Source::Session(s, _) => s.scene().identity(),
            Source::Playback(play, _) => play.runtime().scene().identity(),
        }
    }
    fn tick(&self) -> u64 {
        match &self.source {
            Source::Session(s, _) => s.tick(),
            Source::Playback(play, _) => play.runtime().tick(),
        }
    }
    fn digest(&self) -> Digest {
        match &self.source {
            Source::Session(s, _) => s.digest(),
            Source::Playback(play, _) => play.digest(),
        }
    }
    fn state(&self) -> Result<Value> {
        let state = match &self.source {
            Source::Session(s, _) => s.state(),
            Source::Playback(play, _) => play.runtime().state(),
        };
        Ok(
            json!({"scene":self.identity().scene,"tick":self.tick(),"digest":hex(self.digest()),"state":serde_json::to_value(state)?,"outcome":self.outcome()}),
        )
    }
    fn assets(&self) -> Assets<'_> {
        self.display().presenter.assets()
    }
    fn opened(&self) -> Option<aion_scene::Event> {
        self.display().presenter.opened()
    }
    fn frame(&mut self, viewport: Viewport) -> Frame<'_> {
        let (paused, hint) = match &self.source {
            Source::Session(s, _) => (s.paused(), s.mapper().hint()),
            Source::Playback(..) => (None, None),
        };
        let mut frame = self.display_mut().presenter.frame(viewport);
        frame.full = viewport.full;
        if let Some(hint) = hint {
            frame.hud.hint = hint.into();
        }
        if let Some(reason) = paused {
            frame.hud.banner = if reason == Pause::Stall {
                "Play interrupted"
            } else {
                "Paused"
            }
            .into();
            frame.hud.hint = "Press jump or pause to resume".into();
        }
        frame
    }
    fn start_clock(&mut self, now: u64) {
        if let Source::Session(session, _) = &mut self.source {
            session.start_clock(now);
        }
    }
    fn update(&mut self, command: Command) -> Result<(Status, Option<Shortcut>)> {
        let session = self.live()?;
        let before = (session.tick(), session.gate().epoch(), session.paused());
        let mut shortcut = None;
        session.hooks_mut()?.events.clear();
        let accepted = match command {
            Command::Input { now, event } => {
                let at = event.time_us.min(now);
                if !session.gate().accepts_input() || at < session.input_epoch_us() {
                    false
                } else if let Some(role) = role(
                    &session.hooks().presenter.assets(),
                    &event.input,
                    session.paused().is_some(),
                ) {
                    if let Input::Key {
                        down: true,
                        cancel: false,
                        ..
                    } = event.input
                    {
                        match role {
                            Role::Restart => shortcut = Some(Shortcut::Restart),
                            Role::Next => shortcut = Some(Shortcut::Next),
                            Role::Pause if session.paused().is_none() => {
                                session.pause(Pause::Player, at)?;
                            }
                            Role::Pause | Role::Resume => {
                                session.unpause(now);
                            }
                            _ => {}
                        }
                    }
                    true
                } else if !session.mapper().accepts(&event.input) {
                    false
                } else if session.paused().is_some() {
                    if !matches!(event.input, Input::Key { .. }) {
                        let mapper = session.mapper_mut()?;
                        mapper.map(event.input, &mut Commands::new(&mut vec![]));
                        while let Some(edge) = session.mapper_mut()?.shortcut() {
                            if matches!(edge, Shortcut::Pause | Shortcut::Resume) {
                                session.unpause(now);
                            } else {
                                shortcut = Some(edge);
                            }
                        }
                    }
                    true
                } else {
                    let slot = match &event.input {
                        Input::Key { .. } => 0,
                        Input::Connected(p) | Input::Changed(p) => p.slot.saturating_add(1),
                        Input::Disconnected { slot } => slot.saturating_add(1),
                    };
                    match session.push(slot, at, now, event.input) {
                        Ok(()) => true,
                        Err(Refused::Fault(e)) => return Err(e.into()),
                        Err(_) => false,
                    }
                }
            }
            Command::Advance(now) => {
                session.start_clock(now);
                while session.gate().accepts_input() && session.paused().is_none() {
                    let progress = session.advance(now)?;
                    while let Some(edge) = session.mapper_mut()?.shortcut() {
                        match edge {
                            Shortcut::Pause => {
                                session.pause(Pause::Player, progress.stopped.unwrap_or(now))?;
                            }
                            Shortcut::Resume => {}
                            other => shortcut = Some(other),
                        }
                    }
                    if progress.stopped.is_none() || shortcut.is_some() {
                        break;
                    }
                }
                true
            }
            Command::Suspend { now, time_us } => {
                if session.paused().is_none() && session.gate().accepts_input() {
                    match session.interrupt(time_us, now) {
                        Err(Refused::OldEpoch) => {
                            session.pause(Pause::Focus, now)?;
                        }
                        other => {
                            other?;
                        }
                    }
                }
                true
            }
            Command::Focus(now) => {
                if session.paused() == Some(Pause::Focus) {
                    session.unpause(now);
                }
                true
            }
            Command::Lost { epoch, now } => {
                match session.lost(aion_recovery::Epoch::from_id(epoch), now) {
                    Ok(_) => true,
                    Err(Refused::Fault(e)) => return Err(e.into()),
                    Err(_) => false,
                }
            }
            Command::FrameReady { epoch, tick } => {
                session.frame_ready(aion_recovery::Epoch::from_id(epoch), tick)
            }
            Command::Resume { now, epoch } => {
                session.resume(aion_recovery::Epoch::from_id(epoch), now)
            }
        };
        let tick = session.tick();
        let paused = session.paused().is_some();
        if aion_build::dev().is_some() && before.2.is_some() != paused {
            session.hooks_mut()?.journal.marker(Marker {
                tick,
                action: Action::Pause { paused },
            });
        }
        let gate = session.gate();
        let status = Status {
            tick,
            epoch: gate.epoch().id(),
            phase: gate.phase(),
            path: gate.path(),
            paused,
            changed: before != (tick, gate.epoch(), session.paused()),
            accepted,
            events: session.hooks().events.clone(),
        };
        Ok((status, shortcut))
    }

    fn input(&mut self, event: Input) -> Result<()> {
        let session = self.live()?;
        let mut commands = Vec::new();
        let mapper = session.mapper_mut()?;
        ensure!(mapper.accepts(&event), "invalid input for this scene");
        mapper.map(event, &mut Commands::new(&mut commands));
        ensure!(
            mapper.shortcut().is_none(),
            "use player controls for navigation"
        );
        for c in commands {
            session.submit(c)?;
        }
        Ok(())
    }

    fn step(&mut self, commands: &[Value]) -> Result<()> {
        let tick = self.tick().checked_add(1).context("player tick overflow")?;
        match &mut self.source {
            Source::Session(session, script) => {
                if let Some(script) = script {
                    ensure!(commands.is_empty(), "demo input is already defined");
                    ensure!(
                        tick <= script.ticks(),
                        "demo ends at tick {}",
                        script.ticks()
                    );
                    for c in script.at(tick) {
                        session.submit(c.clone())?;
                    }
                } else {
                    let input = commands
                        .iter()
                        .cloned()
                        .map(serde_json::from_value::<G::Command>)
                        .collect::<Result<Vec<_>, _>>()
                        .context("invalid game command")?;
                    ensure!(
                        session.pending().len().saturating_add(input.len()) <= G::PENDING,
                        "command batch exceeds tick capacity"
                    );
                    for c in input {
                        session.submit(c)?;
                    }
                }
                session.hooks_mut()?.events.clear();
                session.step()?;
            }
            Source::Playback(play, view) => {
                ensure!(commands.is_empty(), "replay input is sealed");
                let game = play.advance()?.context("end of recording")?;
                view.events.clear();
                <Display<V> as Hooks<G>>::committed(view, tick, game.state(), game.events(), true);
            }
        }
        Ok(())
    }
    fn events(&self) -> &[aion_scene::Event] {
        &self.display().events
    }
    fn history(&self) -> &History {
        self.display().journal.history()
    }
    fn mark(&mut self, action: Action) {
        let tick = self.tick();
        self.display_mut().journal.marker(Marker { tick, action });
    }
    fn draw(&mut self, draw: aion_capture::take::Draw, through_us: u64) {
        self.display_mut().journal.draw(draw, through_us);
    }

    fn feedback(&mut self, time: PresentTime) {
        self.display_mut().journal.feedback(time)
    }
    fn truncated(&self) -> bool {
        self.display().journal.failure().is_some()
            || matches!(&self.source,Source::Session(s,_) if s.truncated())
    }
    fn begin(&mut self) -> Result<()> {
        let Source::Session(session, _) = &mut self.source else {
            bail!("cannot record over a sealed replay")
        };
        session.begin_recording()?;
        let view = session.hooks_mut()?;
        view.journal = Journal::default();
        Ok(())
    }
    fn seal(&self, renderer: &str, build: &str) -> Result<Segment> {
        let Source::Session(session, _) = &self.source else {
            bail!("replay already sealed")
        };
        if let Some(error) = session.hooks().journal.failure() {
            bail!("incomplete take. {error:#}");
        }
        Segment::seal(
            &session.recording()?,
            Appearance {
                digest: self.appearance,
                renderer: renderer.to_owned(),
                build: build.to_owned(),
            },
            self.history().clone(),
        )
    }
    fn appearance(&self) -> Digest {
        self.appearance
    }
    fn bank(&self) -> Digest {
        self.bank
    }
    fn cut(&self) -> bool {
        self.display().presenter.cut()
    }
    fn outcome(&self) -> Option<bool> {
        self.display().presenter.outcome()
    }
}

fn role(assets: &Assets<'_>, input: &Input, paused: bool) -> Option<Role> {
    let Input::Key { code, .. } = input else {
        return None;
    };
    let value = assets
        .controls
        .iter()
        .find(|c| c.keys.contains(&code.as_str()))?
        .role?;
    match value {
        Role::Left | Role::Right => None,
        Role::Resume if !paused => None,
        other => Some(other),
    }
}
