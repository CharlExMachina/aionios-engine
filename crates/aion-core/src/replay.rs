use crate::{
    Game, Runtime,
    world::{Identity, Scene},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::fmt;

pub type Digest = [u8; 32];
const MAGIC: &[u8] = b"AIONSCN\x01";
const MAX_HEADER: usize = 8192;
const MAX_COMMANDS: usize = 8_388_608;
const MAX_TICKS: u64 = (MAX_FILE_BYTES / 32 - 1) as u64;
pub const MAX_FILE_BYTES: usize = 256 * 1024 * 1024;

pub fn hex(digest: Digest) -> String {
    blake3::Hash::from_bytes(digest).to_hex().to_string()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    InputOrder(u64),
    BadFile(&'static str),
    Incompatible {
        field: &'static str,
        recorded: String,
        running: String,
    },
    Truncated {
        tick: u64,
    },
    OutsideRecording(u64),
    Diverged {
        tick: u64,
        expected: Digest,
        actual: Digest,
    },
    Codec(postcard::Error),
}
impl From<postcard::Error> for Error {
    fn from(e: postcard::Error) -> Self {
        Self::Codec(e)
    }
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Diverged {
                tick,
                expected,
                actual,
            } => write!(
                f,
                "first divergence at tick {tick}, expected {}, got {}",
                hex(*expected),
                hex(*actual)
            ),
            Error::Truncated { tick } => write!(
                f,
                "recording limit reached at tick {tick}. Begin a new recording to resume"
            ),
            Error::Incompatible {
                field,
                recorded,
                running,
            } => write!(
                f,
                "wrong {field}. Recording requires {recorded}, running {running}"
            ),
            other => write!(f, "{other:?}"),
        }
    }
}
impl std::error::Error for Error {}

#[derive(Clone, Debug, Serialize)]
pub struct Tape<C> {
    ticks: u64,
    batches: Vec<(u64, Vec<C>)>,
}
impl<C> Tape<C> {
    pub fn new(ticks: u64, batches: Vec<(u64, Vec<C>)>) -> Result<Self, Error> {
        let tape = Self { ticks, batches };
        tape.validate()?;
        Ok(tape)
    }
    fn validate(&self) -> Result<(), Error> {
        if self.ticks > MAX_TICKS || self.commands() > MAX_COMMANDS {
            return Err(Error::BadFile("recording duration or command limit"));
        }
        let mut previous = 0;
        for (tick, cmds) in &self.batches {
            if *tick <= previous || *tick > self.ticks || cmds.is_empty() {
                return Err(Error::InputOrder(*tick));
            }
            previous = *tick;
        }
        Ok(())
    }
    pub fn ticks(&self) -> u64 {
        self.ticks
    }
    pub fn commands(&self) -> usize {
        self.batches.iter().map(|(_, b)| b.len()).sum()
    }
    pub fn batches(&self) -> &[(u64, Vec<C>)] {
        &self.batches
    }
    pub fn at(&self, tick: u64) -> &[C] {
        self.batches
            .binary_search_by_key(&tick, |p| p.0)
            .map_or(&[], |n| &self.batches[n].1)
    }
    pub fn after(&self, tick: u64) -> impl Iterator<Item = &[C]> {
        let mut left = &self.batches[self.batches.partition_point(|(t, _)| *t <= tick)..];
        (tick..self.ticks).map(move |before| {
            if let Some(((next, commands), rest)) = left.split_first()
                && *next == before + 1
            {
                left = rest;
                return commands.as_slice();
            }
            &[]
        })
    }
}

fn check_identity(expected: &Identity, running: &Identity) -> Result<(), Error> {
    macro_rules! check {
        ($field:ident) => {
            if expected.$field != running.$field {
                return Err(Error::Incompatible {
                    field: stringify!($field),
                    recorded: format!("{:?}", expected.$field),
                    running: format!("{:?}", running.$field),
                });
            }
        };
    }
    check!(target);
    check!(scene);
    check!(rules);
    check!(hz);
    if expected.gameplay != running.gameplay {
        return Err(Error::Incompatible {
            field: "gameplay",
            recorded: hex(expected.gameplay),
            running: hex(running.gameplay),
        });
    }
    check!(seed);
    check!(options);
    Ok(())
}

fn hash(value: &impl Serialize) -> Result<Digest, Error> {
    Ok(*blake3::hash(&postcard::to_stdvec(value)?).as_bytes())
}

pub struct Chain {
    tick: u64,
    digest: Digest,
    identity: Identity,
    scratch: Vec<u8>,
}

impl Chain {
    pub fn new<G: Game>(runtime: &Runtime<G>) -> Result<Self, Error>
    where
        G::State: Serialize,
    {
        if runtime.tick() != 0 {
            return Err(Error::OutsideRecording(runtime.tick()));
        }
        let identity = runtime.scene().identity();
        let digest = hash(&(MAGIC, identity, runtime.state()))?;
        Ok(Self::at(identity, 0, digest))
    }

    fn at(identity: &Identity, tick: u64, digest: Digest) -> Self {
        Self {
            tick,
            digest,
            identity: identity.clone(),
            scratch: Vec::new(),
        }
    }

    pub fn digest(&self) -> Digest {
        self.digest
    }

    fn next<G: Game>(
        &mut self,
        runtime: &Runtime<G>,
        commands: &[G::Command],
    ) -> Result<Digest, Error>
    where
        G::State: Serialize,
        G::Command: Serialize,
        G::Event: Serialize,
    {
        if self.tick.checked_add(1) != Some(runtime.tick()) {
            return Err(Error::InputOrder(runtime.tick()));
        }
        check_identity(&self.identity, runtime.scene().identity())?;
        self.scratch.clear();
        self.scratch.extend_from_slice(&self.digest);
        self.scratch = postcard::to_extend(
            &(runtime.tick(), commands, runtime.state(), runtime.events()),
            std::mem::take(&mut self.scratch),
        )?;
        Ok(*blake3::hash(&self.scratch).as_bytes())
    }

    fn advance(&mut self, digest: Digest) {
        self.digest = digest;
        self.tick += 1;
    }

    pub fn observe<G: Game>(
        &mut self,
        runtime: &Runtime<G>,
        commands: &[G::Command],
    ) -> Result<Digest, Error>
    where
        G::State: Serialize,
        G::Command: Serialize,
        G::Event: Serialize,
    {
        let digest = self.next(runtime, commands)?;
        self.advance(digest);
        Ok(digest)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Checkpoint<S> {
    offset: u64,
    state: S,
    seal: Digest,
}

fn seal<S: Serialize>(
    identity: &Identity,
    tick: u64,
    digest: Digest,
    state: &S,
) -> Result<Digest, Error> {
    hash(&(identity, tick, digest, state))
}

#[derive(Debug, Clone)]
pub struct Recording<S, C> {
    identity: Identity,
    anchor: Checkpoint<S>,
    tape: Tape<C>,
    marks: Vec<Digest>,
    saves: Vec<Checkpoint<S>>,
}

pub struct Recorder<G: Game> {
    runtime: Runtime<G>,
    chain: Chain,
    history: Recording<G::State, G::Command>,
    limit: usize,
    save_every: u64,
    retained: usize,
    bytes: usize,
    loss: Option<u64>,
}

impl<G: Game> Recorder<G>
where
    G::State: Clone + Serialize,
    G::Command: Clone + Serialize,
    G::Event: Serialize,
{
    pub fn new(runtime: Runtime<G>, limit: usize, save_every: u64) -> Result<Self, Error> {
        let chain = Chain::new(&runtime)?;
        let (history, bytes) = Recording::anchor(&runtime, chain.digest())?;
        Ok(Self {
            runtime,
            chain,
            history,
            limit: limit.min(MAX_COMMANDS),
            save_every,
            retained: 0,
            bytes,
            loss: None,
        })
    }

    pub fn runtime(&self) -> &Runtime<G> {
        &self.runtime
    }

    pub fn digest(&self) -> Digest {
        self.chain.digest()
    }

    pub fn batches(&self) -> &[(u64, Vec<G::Command>)] {
        self.history.tape.batches()
    }

    pub fn lost_at(&self) -> Option<u64> {
        self.loss
    }

    pub fn begin(&mut self) -> Result<(), Error> {
        let (history, bytes) = Recording::anchor(&self.runtime, self.chain.digest())?;
        self.history = history;
        self.bytes = bytes;
        self.retained = 0;
        self.loss = None;
        Ok(())
    }

    pub fn recording(&self) -> Result<&Recording<G::State, G::Command>, Error> {
        match self.loss {
            Some(tick) => Err(Error::Truncated { tick }),
            None => Ok(&self.history),
        }
    }

    pub fn step(&mut self, commands: &[G::Command]) -> Result<&[G::Event], Error> {
        let mut next = Runtime::<G>::from_checkpoint(
            self.runtime.scene().clone(),
            self.runtime.tick(),
            self.runtime.state().clone(),
        );
        next.step(commands);
        let digest = self.chain.next(&next, commands)?;
        if self.loss.is_none() {
            self.retain(&next, commands, digest)?;
        }
        self.chain.advance(digest);
        self.runtime = next;
        Ok(self.runtime.events())
    }

    fn retain(
        &mut self,
        next: &Runtime<G>,
        commands: &[G::Command],
        digest: Digest,
    ) -> Result<(), Error> {
        use postcard::experimental::serialized_size;
        let offset = next.tick() - self.history.start();
        let count = self.retained.saturating_add(commands.len());
        if count > self.limit || offset > MAX_TICKS {
            self.loss = Some(next.tick());
            return Ok(());
        }
        let mut size = self.bytes.saturating_add(32);
        if !commands.is_empty() {
            size = size.saturating_add(serialized_size(&(offset, commands))?);
        }
        let save = if self.save_every > 0 && offset.is_multiple_of(self.save_every) {
            let seal = seal(&self.history.identity, next.tick(), digest, next.state())?;
            size = size.saturating_add(serialized_size(&(offset, next.state(), seal))?);
            Some(Checkpoint {
                offset,
                state: next.state().clone(),
                seal,
            })
        } else {
            None
        };
        if size > MAX_FILE_BYTES {
            self.loss = Some(next.tick());
            return Ok(());
        }
        if let Some(save) = save {
            self.history.saves.push(save);
        }
        if !commands.is_empty() {
            self.history.tape.batches.push((offset, commands.to_vec()));
        }
        self.history.tape.ticks = offset;
        self.history.marks.push(digest);
        self.retained = count;
        self.bytes = size;
        Ok(())
    }
}

pub fn record<G: Game>(
    scene: Scene<G>,
    initial: G::State,
    tape: Tape<G::Command>,
    save_every: u64,
) -> Result<Recording<G::State, G::Command>, Error>
where
    G::State: Serialize + Clone,
    G::Command: Serialize + Clone,
    G::Event: Serialize,
{
    let mut recorder = Recorder::new(Runtime::new(scene, initial), MAX_COMMANDS, save_every)?;
    for commands in tape.after(0) {
        recorder.step(commands)?;
        recorder.recording()?;
    }
    Ok(recorder.history)
}

pub struct Envelope<'a> {
    identity: Identity,
    start: u64,
    ticks: u64,
    payload: &'a [u8],
}

fn take<T: DeserializeOwned>(bytes: &mut &[u8]) -> Result<T, Error> {
    let (value, remaining) = postcard::take_from_bytes(bytes)?;
    *bytes = remaining;
    Ok(value)
}

impl<'a> Envelope<'a> {
    pub fn open(bytes: &'a [u8]) -> Result<Self, Error> {
        if bytes.len() > MAX_FILE_BYTES
            || bytes.len() < MAGIC.len() + 2 + 32
            || !bytes.starts_with(MAGIC)
        {
            return Err(Error::BadFile("size or schema"));
        }
        let (data, checksum) = bytes.split_at(bytes.len() - 32);
        if blake3::hash(data).as_bytes() != checksum {
            return Err(Error::BadFile("checksum mismatch"));
        }
        let data = &data[MAGIC.len()..];
        let length = u16::from_le_bytes([data[0], data[1]]) as usize;
        if length > MAX_HEADER || length > data.len() - 2 {
            return Err(Error::BadFile("header size"));
        }
        let (mut header, payload) = data[2..].split_at(length);
        let (identity, start, ticks): (Identity, u64, u64) = take(&mut header)?;
        if ticks > MAX_TICKS || start.checked_add(ticks).is_none() {
            return Err(Error::BadFile("invalid tick count"));
        }
        if !header.is_empty() || !identity.valid() {
            return Err(Error::BadFile("invalid scene identity"));
        }
        Ok(Self {
            identity,
            start,
            ticks,
            payload,
        })
    }

    pub fn start(&self) -> u64 {
        self.start
    }
    pub fn end(&self) -> u64 {
        self.start + self.ticks
    }

    pub fn identity(&self) -> &Identity {
        &self.identity
    }

    fn split(&self) -> Result<(&'a [Digest], &'a [u8]), Error> {
        let mut payload = self.payload;
        let count: usize = take(&mut payload)?;
        if count != self.ticks as usize + 1 || count > payload.len() / 32 {
            return Err(Error::BadFile("invalid digest count"));
        }
        let (marks, payload) = payload.split_at(count * 32);
        Ok((marks.as_chunks::<32>().0, payload))
    }

    pub fn digest(&self, tick: u64) -> Result<Digest, Error> {
        let (marks, _) = self.split()?;
        let index = tick
            .checked_sub(self.start)
            .and_then(|n| usize::try_from(n).ok());
        index
            .and_then(|i| marks.get(i))
            .copied()
            .ok_or(Error::BadFile("digest outside recording"))
    }

    pub fn decode<G: Game>(self, scene: &Scene<G>) -> Result<Recording<G::State, G::Command>, Error>
    where
        G::State: DeserializeOwned + Serialize + Clone,
        G::Command: DeserializeOwned + Serialize,
    {
        check_identity(&self.identity, scene.identity())?;
        let (marks, mut payload) = self.split()?;
        let anchor = Checkpoint {
            offset: self.start,
            state: take(&mut payload)?,
            seal: take(&mut payload)?,
        };
        let ticks = self.ticks;
        let marks = marks.to_vec();
        let batch_count: usize = take(&mut payload)?;
        if batch_count > ticks as usize {
            return Err(Error::BadFile("too many batches"));
        }
        let mut batches = Vec::new();
        let mut remaining = MAX_COMMANDS;
        for _ in 0..batch_count {
            let tick = take(&mut payload)?;
            let len: usize = take(&mut payload)?;
            remaining = remaining
                .checked_sub(len)
                .ok_or(Error::BadFile("command limit"))?;
            let mut commands = Vec::new();
            for _ in 0..len {
                commands.push(take(&mut payload)?);
            }
            batches.push((tick, commands));
        }
        let tape = Tape::new(ticks, batches)?;
        let saves_count: usize = take(&mut payload)?;
        if saves_count > ticks as usize || saves_count > payload.len() / 33 {
            return Err(Error::BadFile("checkpoint count"));
        }
        let mut saves = Vec::new();
        let mut previous = 0;
        for _ in 0..saves_count {
            let save: Checkpoint<G::State> = take(&mut payload)?;
            if save.offset <= previous || save.offset > ticks {
                return Err(Error::BadFile("checkpoint order"));
            }
            previous = save.offset;
            saves.push(save);
        }
        if !payload.is_empty() {
            return Err(Error::BadFile("trailing data"));
        }
        let recording = Recording {
            identity: self.identity,
            anchor,
            tape,
            marks,
            saves,
        };
        recording.check_seal(&recording.anchor, recording.start())?;
        for checkpoint in &recording.saves {
            recording.check_seal(checkpoint, recording.start() + checkpoint.offset)?;
        }
        Ok(recording)
    }
}

impl<S: Serialize + Clone, C: Serialize> Recording<S, C> {
    fn anchor<G: Game<State = S, Command = C>>(
        game: &Runtime<G>,
        digest: Digest,
    ) -> Result<(Self, usize), Error> {
        let identity = game.scene().identity().clone();
        let anchor = Checkpoint {
            offset: game.tick(),
            state: game.state().clone(),
            seal: seal(&identity, game.tick(), digest, game.state())?,
        };
        let bytes = postcard::experimental::serialized_size(&(&identity, &anchor))?
            + MAGIC.len()
            + 2
            + 40
            + 64;
        if bytes > MAX_FILE_BYTES {
            return Err(Error::BadFile("anchor exceeds file limit"));
        }
        Ok((
            Self {
                identity,
                anchor,
                tape: Tape::new(0, Vec::new())?,
                marks: vec![digest],
                saves: Vec::new(),
            },
            bytes,
        ))
    }

    pub fn identity(&self) -> &Identity {
        &self.identity
    }

    pub fn start(&self) -> u64 {
        self.anchor.offset
    }

    pub fn end(&self) -> u64 {
        self.start() + self.tape.ticks()
    }

    pub fn tape(&self) -> &Tape<C> {
        &self.tape
    }

    pub fn initial(&self) -> &S {
        &self.anchor.state
    }

    pub fn checkpoints(&self) -> impl Iterator<Item = u64> + '_ {
        self.saves.iter().map(|c| self.start() + c.offset)
    }

    pub fn digest(&self, tick: u64) -> Option<Digest> {
        self.marks
            .get(usize::try_from(tick.checked_sub(self.start())?).ok()?)
            .copied()
    }

    pub fn final_digest(&self) -> Digest {
        *self.marks.last().expect("anchor digest")
    }

    fn check_seal(&self, checkpoint: &Checkpoint<S>, tick: u64) -> Result<(), Error> {
        let digest = self.digest(tick).ok_or(Error::OutsideRecording(tick))?;
        if checkpoint.seal != seal(&self.identity, tick, digest, &checkpoint.state)? {
            return Err(Error::BadFile("checkpoint seal mismatch"));
        }
        Ok(())
    }

    fn check(&self, tick: u64, actual: Digest) -> Result<(), Error> {
        let expected = self.digest(tick).ok_or(Error::OutsideRecording(tick))?;
        if expected != actual {
            return Err(Error::Diverged {
                tick,
                expected,
                actual,
            });
        }
        Ok(())
    }

    pub fn verify<G: Game<State = S, Command = C>>(
        &self,
        scene: &Scene<G>,
    ) -> Result<Runtime<G>, Error>
    where
        G::Event: Serialize,
    {
        self.replay(scene, self.start(), self.end())
    }

    pub fn replay<G: Game<State = S, Command = C>>(
        &self,
        scene: &Scene<G>,
        from: u64,
        through: u64,
    ) -> Result<Runtime<G>, Error>
    where
        G::Event: Serialize,
    {
        if through < from || through > self.end() {
            return Err(Error::OutsideRecording(through));
        }
        let mut replay = self.seek(scene, from)?;
        while replay.runtime.tick() < through {
            replay.advance()?;
        }
        Ok(replay.runtime)
    }

    pub fn seek<G: Game<State = S, Command = C>>(
        &self,
        scene: &Scene<G>,
        tick: u64,
    ) -> Result<Playback<'_, G>, Error>
    where
        G::Event: Serialize,
    {
        check_identity(&self.identity, scene.identity())?;
        if !(self.start()..=self.end()).contains(&tick) {
            return Err(Error::OutsideRecording(tick));
        }
        let index = self
            .saves
            .partition_point(|s| s.offset <= tick - self.start());
        let (checkpoint, at) = if index == 0 {
            (&self.anchor, self.start())
        } else {
            let cp = &self.saves[index - 1];
            (cp, self.start() + cp.offset)
        };
        self.check_seal(checkpoint, at)?;
        let runtime = Runtime::<G>::from_checkpoint(scene.clone(), at, checkpoint.state.clone());
        let chain = if at == 0 {
            let chain = Chain::new(&runtime)?;
            self.check(at, chain.digest())?;
            chain
        } else {
            Chain::at(&self.identity, at, self.marks[(at - self.start()) as usize])
        };
        let mut playback = Playback {
            recording: History::Borrowed(self),
            runtime,
            chain,
            checkpoint: index,
        };
        while playback.runtime.tick() < tick {
            playback.advance()?;
        }
        Ok(playback)
    }

    pub fn into_playback<G: Game<State = S, Command = C> + 'static>(
        self,
        scene: &Scene<G>,
    ) -> Result<Playback<'static, G>, Error>
    where
        G::Event: Serialize,
    {
        let Playback {
            runtime,
            chain,
            checkpoint,
            ..
        } = self.seek(scene, self.start())?;
        Ok(Playback {
            recording: History::Owned(Box::new(self)),
            runtime,
            chain,
            checkpoint,
        })
    }

    pub fn encode(&self) -> Result<Vec<u8>, Error> {
        let header = postcard::to_stdvec(&(&self.identity, self.start(), self.tape.ticks))?;
        if header.len() > MAX_HEADER {
            return Err(Error::BadFile("header size"));
        }
        let mut buf = Vec::with_capacity(self.marks.len() * 32 + header.len() + 128);
        buf.extend_from_slice(MAGIC);
        buf.extend_from_slice(&(header.len() as u16).to_le_bytes());
        buf.extend_from_slice(&header);
        buf = postcard::to_extend(
            &(
                &self.marks,
                &self.anchor.state,
                self.anchor.seal,
                &self.tape.batches,
                &self.saves,
            ),
            buf,
        )?;
        let checksum = blake3::hash(&buf);
        buf.extend_from_slice(checksum.as_bytes());
        if buf.len() > MAX_FILE_BYTES {
            return Err(Error::BadFile("recording too large"));
        }
        Ok(buf)
    }

    pub fn decode<G: Game<State = S, Command = C>>(
        scene: &Scene<G>,
        bytes: &[u8],
    ) -> Result<Self, Error>
    where
        S: DeserializeOwned,
        C: DeserializeOwned,
    {
        Envelope::open(bytes)?.decode(scene)
    }
}

enum History<'a, S, C> {
    Borrowed(&'a Recording<S, C>),
    Owned(Box<Recording<S, C>>),
}

impl<S, C> std::ops::Deref for History<'_, S, C> {
    type Target = Recording<S, C>;
    fn deref(&self) -> &Self::Target {
        match self {
            Self::Borrowed(r) => r,
            Self::Owned(r) => r,
        }
    }
}

pub struct Playback<'a, G: Game> {
    recording: History<'a, G::State, G::Command>,
    runtime: Runtime<G>,
    chain: Chain,
    checkpoint: usize,
}

impl<G: Game> Playback<'_, G>
where
    G::State: Clone + Serialize,
    G::Command: Serialize,
    G::Event: Serialize,
{
    pub fn runtime(&self) -> &Runtime<G> {
        &self.runtime
    }

    pub fn digest(&self) -> Digest {
        self.chain.digest()
    }

    pub fn advance(&mut self) -> Result<Option<&Runtime<G>>, Error> {
        if self.runtime.tick() == self.recording.end() {
            return Ok(None);
        }
        let mut next = Runtime::<G>::from_checkpoint(
            self.runtime.scene().clone(),
            self.runtime.tick(),
            self.runtime.state().clone(),
        );
        let offset = next.tick() + 1 - self.recording.start();
        let commands = self.recording.tape.at(offset);
        next.step(commands);
        let digest = self.chain.next(&next, commands)?;
        self.recording.check(next.tick(), digest)?;
        if let Some(save) = self.recording.saves.get(self.checkpoint)
            && save.offset == offset
        {
            if save.seal != seal(&self.recording.identity, next.tick(), digest, next.state())? {
                return Err(Error::BadFile("inconsistent checkpoint"));
            }
            self.checkpoint += 1;
        }
        self.chain.advance(digest);
        self.runtime = next;
        Ok(Some(&self.runtime))
    }
}
