//! Optional verified recording. All hashes cover ordered commands, state and
//! events. Games must use canonical serialization (ordered fields, no HashMap,
//! no pointer-sized handles or skipped authoritative fields).
#![forbid(unsafe_code)]
use aion_core::{Game, Runtime};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::fmt;

pub type Digest = [u8; 32];
const MAGIC: &[u8] = b"AIONRPL\x01";
pub const MAX_FILE_BYTES: usize = 256 * 1024 * 1024;

pub fn hex(digest: Digest) -> String {
    blake3::Hash::from_bytes(digest).to_hex().to_string()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    InputOrder(u64),
    BadFile(&'static str),
    Incompatible {
        recorded: String,
        running: String,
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
            other => write!(f, "{other:?}"),
        }
    }
}
impl std::error::Error for Error {}

/// A compact, sparse input script. The batch order within a tick is final.
#[derive(Clone, Debug, Serialize, Deserialize)]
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
    /// Iterate tick-ordered borrowed commands without cloning or per-tick searches.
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

/// Hash a run in constant memory. Identical behavior under two explicitly
/// compared rule versions must produce identical digests, so the build id is
/// in the recording header and excluded from the behavioral chain.
pub struct Chain {
    tick: u64,
    digest: Digest,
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
        let mut scratch = postcard::to_stdvec(&(MAGIC, G::TICK_HZ, runtime.state()))?;
        let digest = *blake3::hash(&scratch).as_bytes();
        scratch.reserve(128);
        Ok(Self {
            tick: 0,
            digest,
            scratch,
        })
    }
    pub fn digest(&self) -> Digest {
        self.digest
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
        if self.tick.checked_add(1) != Some(runtime.tick()) {
            return Err(Error::InputOrder(runtime.tick()));
        }
        self.scratch.clear();
        self.scratch.extend_from_slice(&self.digest);
        self.scratch = postcard::to_extend(
            &(runtime.tick(), commands, runtime.state(), runtime.events()),
            std::mem::take(&mut self.scratch),
        )?;
        self.digest = *blake3::hash(&self.scratch).as_bytes();
        self.tick = runtime.tick();
        Ok(self.digest)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Checkpoint<S> {
    tick: u64,
    state: S,
    seal: Digest,
}

fn seal_state<S: Serialize>(tick: u64, digest: Digest, state: &S) -> Result<Digest, Error> {
    Ok(*blake3::hash(&postcard::to_stdvec(&(tick, digest, state))?).as_bytes())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Recording<S, C> {
    rules: String,
    hz: u32,
    initial: S,
    tape: Tape<C>,
    // Index 0 is the initial state. Subsequent entries include ordered events.
    marks: Vec<Digest>,
    saves: Vec<Checkpoint<S>>,
}

pub fn record<G: Game>(
    initial: G::State,
    tape: Tape<G::Command>,
    save_every: u64,
) -> Result<Recording<G::State, G::Command>, Error>
where
    G::State: Serialize + Clone,
    G::Command: Serialize,
    G::Event: Serialize,
{
    tape.validate()?;
    if tape.ticks >= (MAX_FILE_BYTES / 32) as u64 {
        return Err(Error::BadFile("split long sessions into segments"));
    }
    let mut game = Runtime::<G>::new(initial.clone());
    let mut chain = Chain::new(&game)?;
    let mut marks = Vec::with_capacity(tape.ticks as usize + 1);
    let mut saves = Vec::new();
    marks.push(chain.digest());
    for commands in tape.after(0) {
        game.step(commands);
        let digest = chain.observe(&game, commands)?;
        marks.push(digest);
        let tick = game.tick();
        if save_every != 0 && tick.is_multiple_of(save_every) {
            saves.push(Checkpoint {
                tick,
                state: game.state().clone(),
                seal: seal_state(tick, digest, game.state())?,
            });
        }
    }
    Ok(Recording {
        rules: G::RULES.to_owned(),
        hz: G::TICK_HZ,
        initial,
        tape,
        marks,
        saves,
    })
}

impl<S: Serialize + Clone, C: Serialize> Recording<S, C> {
    pub fn tape(&self) -> &Tape<C> {
        &self.tape
    }
    pub fn rules(&self) -> &str {
        &self.rules
    }
    pub fn hz(&self) -> u32 {
        self.hz
    }
    pub fn initial(&self) -> &S {
        &self.initial
    }
    pub fn checkpoints(&self) -> impl Iterator<Item = u64> + '_ {
        self.saves.iter().map(|c| c.tick)
    }
    pub fn digest(&self, tick: u64) -> Option<Digest> {
        self.marks.get(usize::try_from(tick).ok()?).copied()
    }
    pub fn final_digest(&self) -> Digest {
        *self.marks.last().expect("initial digest")
    }
    /// Strict verification always begins at the original initial state.
    pub fn verify<G: Game<State = S, Command = C>>(&self) -> Result<Runtime<G>, Error>
    where
        G::Event: Serialize,
    {
        self.replay::<G>(0, self.tape.ticks)
    }
    /// Restore the latest checkpoint at or before 'from', then check each new
    /// tick up to 'through'. Restore emits no historical events. To inspect
    /// events AT tick k, pass k-1 as the checkpoint limit.
    pub fn replay<G: Game<State = S, Command = C>>(
        &self,
        from: u64,
        through: u64,
    ) -> Result<Runtime<G>, Error>
    where
        G::Event: Serialize,
    {
        if self.rules != G::RULES || self.hz != G::TICK_HZ {
            return Err(Error::Incompatible {
                recorded: self.rules.clone(),
                running: G::RULES.to_owned(),
            });
        }
        if through > self.tape.ticks || from > through {
            return Err(Error::OutsideRecording(through));
        }
        let index = self.saves.partition_point(|s| s.tick <= from);
        let (mut game, mut chain) = if index == 0 {
            let game = Runtime::<G>::new(self.initial.clone());
            let chain = Chain::new(&game)?;
            self.check(0, chain.digest())?;
            (game, chain)
        } else {
            let cp = &self.saves[index - 1];
            let tick = cp.tick;
            let digest = self.marks[tick as usize];
            if cp.seal != seal_state(tick, digest, &cp.state)? {
                return Err(Error::BadFile("checkpoint seal mismatch"));
            }
            (
                Runtime::<G>::from_checkpoint(tick, cp.state.clone()),
                Chain {
                    tick,
                    digest,
                    scratch: Vec::new(),
                },
            )
        };
        let start = game.tick();
        let mut save = index;
        for commands in self.tape.after(start).take((through - start) as usize) {
            game.step(commands);
            let digest = chain.observe(&game, commands)?;
            self.check(game.tick(), digest)?;
            if let Some(cp) = self.saves.get(save)
                && cp.tick == game.tick()
            {
                if cp.seal != seal_state(cp.tick, digest, game.state())?
                    || cp.seal != seal_state(cp.tick, digest, &cp.state)?
                {
                    return Err(Error::BadFile("inconsistent checkpoint"));
                }
                save += 1;
            }
        }
        Ok(game)
    }
    fn check(&self, tick: u64, actual: Digest) -> Result<(), Error> {
        let expected = self.marks[tick as usize];
        if expected != actual {
            return Err(Error::Diverged {
                tick,
                expected,
                actual,
            });
        }
        Ok(())
    }
    /// Compare a new build from tick zero. Never load a previous build's saves.
    /// A divergence may be intentional. Keep a separate gameplay assertion.
    pub fn compare<G: Game<State = S, Command = C>>(&self) -> Result<Runtime<G>, Error>
    where
        G::Event: Serialize,
    {
        if self.hz != G::TICK_HZ {
            return Err(Error::BadFile("incompatible tick rate"));
        }
        let mut game = Runtime::<G>::new(self.initial.clone());
        let mut chain = Chain::new(&game)?;
        self.check(0, chain.digest())?;
        for commands in self.tape.after(0) {
            game.step(commands);
            self.check(game.tick(), chain.observe(&game, commands)?)?;
        }
        Ok(game)
    }
    /// Versioned, integrity-checked container. This detects accidental corruption,
    /// not malicious forgery. Use trusted local recordings with the same schema.
    pub fn encode(&self) -> Result<Vec<u8>, Error> {
        let mut buf = Vec::with_capacity(self.marks.len() * 32 + 128);
        buf.extend_from_slice(MAGIC);
        buf = postcard::to_extend(self, buf)?;
        let checksum = blake3::hash(&buf);
        buf.extend_from_slice(checksum.as_bytes());
        if buf.len() > MAX_FILE_BYTES {
            return Err(Error::BadFile("recording too large"));
        }
        Ok(buf)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, Error>
    where
        S: DeserializeOwned,
        C: DeserializeOwned,
    {
        if bytes.len() > MAX_FILE_BYTES
            || bytes.len() < MAGIC.len() + 32
            || !bytes.starts_with(MAGIC)
        {
            return Err(Error::BadFile("size or version"));
        }
        let (payload, checksum) = bytes.split_at(bytes.len() - 32);
        if blake3::hash(payload).as_bytes() != checksum {
            return Err(Error::BadFile("checksum mismatch"));
        }
        let (r, trailing): (Self, _) = postcard::take_from_bytes(&payload[MAGIC.len()..])?;
        if !trailing.is_empty()
            || r.hz == 0
            || r.marks.len().checked_sub(1).map(|n| n as u64) != Some(r.tape.ticks)
        {
            return Err(Error::BadFile("header or tick count"));
        }
        r.tape.validate()?;
        let mut prev = 0;
        for cp in &r.saves {
            if cp.tick <= prev || cp.tick > r.tape.ticks {
                return Err(Error::BadFile("checkpoint order"));
            }
            prev = cp.tick;
        }
        Ok(r)
    }
}
