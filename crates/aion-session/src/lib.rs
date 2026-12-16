//! One interactive session host for any [`aion_core::Game`].
//!
//! A [`Session`] owns everything between a player's devices and the sealed
//! commands a tick consumes: the tick clock ([`aion_input::Timeline`]),
//! timestamped device input ([`aion_input::Queue`]) and untimed commands, the
//! bounded pending tick, paused-edit previews on a disposable copy, the replay
//! digest chain ([`aion_replay::Chain`]), a recording of every committed
//! command, and the device-loss gate ([`aion_recovery::Gate`]).
//!
//! The game supplies only game facts, through [`Controls`]: how many commands
//! one tick may hold, how a device change maps to commands ([`Mapper`]), which
//! commands bring every held control to rest ([`Controls::rest`]), and
//! optionally how a command previews without advancing time.
//!
//! **Determinism.** Nothing here reads a clock, a thread or the platform. Every
//! time is a host-supplied microsecond value, and host time only decides
//! *which tick* a command joins. The simulation sees sealed commands only, so a
//! recording replays to the same digests on any machine and on
//! `wasm32-unknown-unknown`.
//!
//! **The overflow rule.** One rule for timed and untimed input; see
//! [`Refused::Full`] and `docs/Session.md`. An input that does not fit is
//! refused, the timed input epoch ends (queued samples are discarded and the
//! mapper forgets held devices), and the game's rest commands are appended to
//! the next tick, so every control held when the overflow happened ends in
//! that tick. A release refused after this has nothing left to release.
//!
//! **Refusals are values.** No method panics on input, timing or recovery
//! order; each refusal says why ([`Refused`], [`RecordError`]).
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use aion_core::{Game, Runtime};
use aion_input::{Queue, Rejected, Timeline};
use aion_recovery::{Epoch, Gate, Ticket};
use aion_replay::{Chain, Digest, Recording, Tape};
use core::num::NonZeroU32;
use serde::Serialize;
use std::fmt;

/// Device interpretation: turns one device change into zero or more commands.
///
/// A mapper is host state upstream of the recording. Replays never run it.
pub trait Mapper<C> {
    /// One device observation (a key edge, a stick sample, a disconnect).
    type Change;
    /// Append the commands `change` produces, in order. `commands` already
    /// holds the tick's pending commands. Appending nothing is allowed (a key
    /// repeat, a dead-zone sample), and so is amending the last command to
    /// coalesce movement within the tick, as the input contract recommends.
    /// Never remove commands. When the result does not fit, the session
    /// restores the length and the last command it had before this call.
    fn map(&mut self, change: Self::Change, commands: &mut Vec<C>);
    /// Forget every held device state. After `clear`, no later change may
    /// produce a release or cancel for a press observed before it. The
    /// session calls this whenever an input epoch ends, right after it has
    /// queued the game's rest commands, so the game never sees a second end
    /// for the same control.
    fn clear(&mut self);
}

/// A mapper for games whose timed input already is the command: each change
/// is appended unchanged.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Direct;
impl<C> Mapper<C> for Direct {
    type Change = C;
    fn map(&mut self, change: C, commands: &mut Vec<C>) {
        commands.push(change);
    }
    fn clear(&mut self) {}
}

/// The game facts a [`Session`] needs. Everything else is engine code.
pub trait Controls:
    Game<State: Clone + Serialize, Command: Clone + Serialize, Event: Clone + Serialize>
{
    /// Commands one tick accepts from devices and [`Session::submit`]. Past
    /// it the [overflow rule](Refused::Full) applies. A tick can exceed it by
    /// at most one [`rest`](Self::rest) batch. Must be at least 1.
    const PENDING: usize;
    /// Device interpretation for timestamped input. Use [`Direct`] when the
    /// timed change already is a command.
    type Mapper: Mapper<Self::Command> + Default;
    /// Append the commands that end every control `state` holds (a held
    /// button, steering, a charge). Applied after them, the state must hold
    /// nothing. Append nothing when nothing is held. Keep it short: it is the
    /// only thing that may exceed [`PENDING`](Self::PENDING).
    ///
    /// `state` is the preview (committed state plus pending commands) when
    /// the game implements [`preview`](Self::preview), and the committed
    /// state otherwise. A game without a preview should return commands
    /// that are correct whatever is pending, such as an unconditional clear.
    fn rest(state: &Self::State, commands: &mut Vec<Self::Command>);
    /// Apply one pending command to a disposable copy of the state without
    /// advancing time, so a paused edit shows at once. The default shows no
    /// preview. Must not be observable by the committed simulation: the
    /// copy is discarded at every commit.
    fn preview(state: &mut Self::State, command: &Self::Command, events: &mut Vec<Self::Event>) {
        let _ = (state, command, events);
    }
}

/// Per-tick host hooks for the calls that commit ticks
/// ([`Session::advance_with`], [`Session::step_with`],
/// [`Session::interrupt_with`]). `()` has no hooks.
pub trait Hooks<G: Game> {
    /// Append sealed commands to `tick`, after its live commands: a demo, a
    /// tour, a bot, a remote peer or a recorded tape. They are not capped by
    /// [`Controls::PENDING`]; their source bounds them. They are recorded
    /// and digested like every other command.
    fn script(&mut self, tick: u64, commands: &mut Vec<G::Command>) {
        let _ = (tick, commands);
    }
    /// Observe `tick` right after it committed, with its state and events:
    /// presentation that must advance once per tick (poses, particles,
    /// audio). Shared references only, so nothing here reaches the rules.
    fn committed(&mut self, tick: u64, state: &G::State, events: &[G::Event]) {
        let _ = (tick, state, events);
    }
}
impl<G: Game> Hooks<G> for () {}
/// A tape scripts its own commands: playing it back in a fresh session
/// commits exactly the recorded ticks.
impl<G: Game> Hooks<G> for Tape<G::Command>
where
    G::Command: Clone,
{
    fn script(&mut self, tick: u64, commands: &mut Vec<G::Command>) {
        commands.extend_from_slice(self.at(tick));
    }
}

/// The device change type a game's mapper reads.
pub type Change<G> = <<G as Controls>::Mapper as Mapper<<G as Game>::Command>>::Change;

/// Why a session is paused. A pause stops the clock without debt; untimed
/// commands are still accepted as previewed edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Pause {
    /// The player or host asked for it.
    Player,
    /// The host lost focus or visibility ([`Session::interrupt`]).
    Focus,
    /// The host stopped calling [`Session::advance`] for longer than
    /// [`Config::max_gap_us`]; the missed time is dropped, not replayed.
    Stall,
}
impl fmt::Display for Pause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Player => "paused by the player",
            Self::Focus => "paused on focus loss",
            Self::Stall => "paused after a host stall",
        })
    }
}

/// Why a session refused an input or a step. A refusal changes nothing,
/// except [`Full`](Self::Full), whose effect is the overflow rule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The recovery gate is not live: a device or context loss is pending.
    Suspended,
    /// The session is paused. Timed input and [`Session::advance`] wait for
    /// [`Session::unpause`]; untimed commands and [`Session::step`] still work.
    Paused(Pause),
    /// **The overflow rule.** The input did not fit: the pending tick holds
    /// [`Controls::PENDING`] commands, or the timed queue is full. The input
    /// is refused, the timed input epoch ends (the `discarded` queued samples
    /// are dropped and the mapper forgets held devices), and when any command
    /// entered the simulation since the last rest, the game's
    /// [`rest`](Controls::rest) commands are appended to the next tick.
    /// Commands accepted earlier stay. Every control held when this happened
    /// therefore ends in the next tick, exactly once, and a release refused
    /// later has nothing left to release.
    Full {
        /// Queued timed samples dropped with the old epoch.
        discarded: usize,
    },
    /// The sample is older than the current input epoch (a callback from
    /// before a pause, overflow or loss).
    OldEpoch,
    /// The source index is not below the session's `SOURCES`.
    InvalidSource,
    /// The digest chain failed to serialize a committed tick (the game's
    /// state, command or event serialization is not canonical). The session
    /// refuses everything afterwards; its committed state stays readable.
    Fault(aion_replay::Error),
}
impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Suspended => f.write_str("input suspended until recovery resumes"),
            Self::Paused(p) => write!(f, "{p}"),
            Self::Full { discarded } => write!(
                f,
                "input overflow: held controls rested, {discarded} queued samples discarded"
            ),
            Self::OldEpoch => f.write_str("sample from an earlier input epoch"),
            Self::InvalidSource => f.write_str("invalid input source"),
            Self::Fault(e) => write!(f, "digest chain fault: {e}"),
        }
    }
}
impl std::error::Error for Refused {}

/// Why [`Session::recording`] cannot rebuild a recording.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecordError {
    /// More than [`Config::record_limit`] commands were committed; the live
    /// session kept playing but stopped recording.
    Truncated,
    /// Replaying the recorded commands did not reproduce the live digest.
    Mismatch {
        /// The live session's digest.
        live: Digest,
        /// The digest of the rebuilt recording.
        replayed: Digest,
    },
    /// The replay crate refused the tape or the run.
    Replay(aion_replay::Error),
}
impl From<aion_replay::Error> for RecordError {
    fn from(e: aion_replay::Error) -> Self {
        Self::Replay(e)
    }
}
impl fmt::Display for RecordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated => f.write_str("recording limit reached"),
            Self::Mismatch { live, replayed } => write!(
                f,
                "live digest {} differs from replayed {}",
                aion_replay::hex(*live),
                aion_replay::hex(*replayed)
            ),
            Self::Replay(e) => write!(f, "{e}"),
        }
    }
}
impl std::error::Error for RecordError {}

/// Host policy for one session. None of it enters the simulation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    /// Ticks per second of host time. Usually the game's `TICK_HZ`; a lower
    /// rate plays in slow motion with identical ticks.
    pub rate: NonZeroU32,
    /// The longest gap between two [`Session::advance`] calls that is still
    /// played. A longer gap pauses with [`Pause::Stall`] instead of catching
    /// up, so a hitch can never spiral.
    pub max_gap_us: u64,
    /// Committed commands kept for [`Session::recording`]. Past it the
    /// session keeps playing and reports [`RecordError::Truncated`]. Zero
    /// keeps a recording only while no command is committed.
    pub record_limit: usize,
    /// Checkpoint interval, in ticks, of rebuilt recordings. Zero stores none.
    pub save_every: u64,
}
impl Config {
    /// Real-time play at `G::TICK_HZ`: a 150 ms stall limit, 262,144
    /// recorded commands and a checkpoint every ten seconds of ticks.
    pub fn of<G: Game>() -> Self {
        let rate = NonZeroU32::new(G::TICK_HZ).unwrap_or(NonZeroU32::MIN);
        Self {
            rate,
            max_gap_us: 150_000,
            record_limit: 262_144,
            save_every: u64::from(rate.get()) * 10,
        }
    }
}

/// Host-side diagnostics. Never part of the digest.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Counters {
    /// Timed samples accepted.
    pub samples: u64,
    /// Samples stamped in the future (clamped to `now`) or behind their
    /// source's previous sample (clamped forward).
    pub clamps: u64,
    /// Samples stamped (before the per-source clamp) inside an already
    /// committed tick; they join the first unsealed tick.
    pub late: u64,
    /// Samples refused as [`Refused::OldEpoch`].
    pub stale: u64,
    /// Samples refused as [`Refused::InvalidSource`].
    pub invalid: u64,
    /// Times the [overflow rule](Refused::Full) applied.
    pub overflows: u64,
    /// Queued samples dropped when an input epoch ended.
    pub discarded: u64,
    /// Rest batches appended (overflow, pause, focus loss, device loss).
    pub rests: u64,
    /// Pauses caused by a host stall.
    pub stalls: u64,
    /// Most timed samples queued at once.
    pub peak_queue: usize,
    /// Most commands pending for one tick.
    pub peak_pending: usize,
}

/// What [`Session::lost`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Loss {
    /// The gate's decision: the new epoch, the selected path and the frozen
    /// tick the host must redraw before [`Session::frame_ready`].
    pub ticket: Ticket,
    /// Rest commands appended to the pending tick; they are the last
    /// `rested` entries of [`Session::pending`]. Zero when nothing was held
    /// or when the loss interrupted a recovery rather than live play.
    pub rested: usize,
    /// Queued timed samples dropped with the old input epoch.
    pub discarded: usize,
}

/// One interactive session of game `G`.
///
/// `QUEUE` bounds the timed samples waiting for their tick and `SOURCES` is
/// the number of physical input sources (each keeps its own clock clamp).
///
/// **Committed and pending.** [`tick`](Self::tick), [`state`](Self::state)
/// and [`digest`](Self::digest) describe the last committed tick only.
/// Commands accepted since are pending for the next tick and are applied to
/// a disposable copy, the [`preview`](Self::preview). A commit discards the
/// copy and steps the committed state with the pending commands, so a preview
/// never reaches the digest.
///
/// **Time.** Timed samples carry host microseconds and join the tick whose
/// interval contains them ([`Timeline::cutoff`]). [`advance`](Self::advance)
/// commits every tick the clock has completed. Every pause, unpause, loss,
/// resume and overflow starts a new input epoch: samples stamped before it
/// are refused. Unpausing and resuming also re-anchor the clock at the
/// committed tick, so paused or lost time is never owed.
///
/// **Recovery.** The session owns one [`Gate`]. [`lost`](Self::lost) freezes
/// input and stepping; [`frame_ready`](Self::frame_ready) and
/// [`resume`](Self::resume), for the current epoch and in that order, make it
/// live again, or [`exhausted`](Self::exhausted) gives up. Stale epochs are
/// refused without effect.
pub struct Session<G: Controls, const QUEUE: usize = 256, const SOURCES: usize = 8> {
    config: Config,
    runtime: Runtime<G>,
    initial: G::State,
    chain: Chain,
    fault: Option<aion_replay::Error>,
    gate: Gate,
    paused: Option<Pause>,
    clock: Timeline,
    last_us: u64,
    seen_us: u64,
    alpha: u32,
    queue: Box<Queue<Change<G>, QUEUE, SOURCES>>,
    epoch_us: u64,
    mapper: G::Mapper,
    pending: Vec<G::Command>,
    preview: G::State,
    preview_events: Vec<G::Event>,
    preview_stale: bool,
    unrested: bool,
    unrested_timed: bool,
    scratch: Vec<G::Command>,
    events: Vec<(u64, G::Event)>,
    batches: Vec<(u64, Vec<G::Command>)>,
    recorded: usize,
    truncated: bool,
    counters: Counters,
}

impl<G: Controls, const QUEUE: usize, const SOURCES: usize> Session<G, QUEUE, SOURCES> {
    /// A live session at tick 0 whose clock starts at `now_us`.
    ///
    /// Fails only when the digest chain cannot serialize `initial`.
    pub fn new(initial: G::State, now_us: u64, config: Config) -> Result<Self, aion_replay::Error> {
        const {
            assert!(G::TICK_HZ != 0, "a session needs a nonzero tick rate");
            assert!(G::PENDING > 0, "a tick must accept at least one command");
            assert!(
                QUEUE > 0 && SOURCES > 0,
                "a session needs a queue and a source"
            );
        }
        let runtime = Runtime::<G>::new(initial.clone());
        let chain = Chain::new(&runtime)?;
        let mut queue = Box::<Queue<Change<G>, QUEUE, SOURCES>>::default();
        queue.reset(now_us);
        Ok(Self {
            config,
            preview: initial.clone(),
            initial,
            runtime,
            chain,
            fault: None,
            gate: Gate::new(),
            paused: None,
            clock: Timeline::new(config.rate, now_us, 0),
            last_us: now_us,
            seen_us: now_us,
            alpha: 0,
            queue,
            epoch_us: now_us,
            mapper: G::Mapper::default(),
            pending: Vec::new(),
            preview_events: Vec::new(),
            preview_stale: false,
            unrested: false,
            unrested_timed: false,
            scratch: Vec::new(),
            events: Vec::new(),
            batches: Vec::new(),
            recorded: 0,
            truncated: false,
            counters: Counters::default(),
        })
    }

    /// The policy this session was made with.
    pub fn config(&self) -> &Config {
        &self.config
    }
    /// The committed tick (0 before the first commit).
    pub fn tick(&self) -> u64 {
        self.runtime.tick()
    }
    /// The committed state, without pending commands.
    pub fn state(&self) -> &G::State {
        self.runtime.state()
    }
    /// The state the session started from.
    pub fn initial(&self) -> &G::State {
        &self.initial
    }
    /// The replay digest chain after the committed tick.
    pub fn digest(&self) -> Digest {
        self.chain.digest()
    }
    /// Commands pending for the next tick, in commit order.
    pub fn pending(&self) -> &[G::Command] {
        &self.pending
    }
    /// The committed state with every pending command previewed, and the
    /// events those previews produced. The committed state and the last
    /// tick's events when nothing is pending.
    pub fn preview(&self) -> (&G::State, &[G::Event]) {
        if self.pending.is_empty() {
            (self.runtime.state(), self.runtime.events())
        } else {
            (&self.preview, &self.preview_events)
        }
    }
    /// What to draw: the [`preview`](Self::preview) while the gate is live,
    /// and the committed tick with no events while a loss is pending, since
    /// that frozen tick is what [`frame_ready`](Self::frame_ready) confirms.
    pub fn shown(&self) -> (&G::State, &[G::Event]) {
        if self.gate.accepts_input() {
            self.preview()
        } else {
            (self.runtime.state(), &[])
        }
    }
    /// Events of every tick committed by the latest [`advance`](Self::advance),
    /// [`step`](Self::step) or [`interrupt`](Self::interrupt) call, tagged
    /// with their tick, in order.
    pub fn events(&self) -> &[(u64, G::Event)] {
        &self.events
    }
    /// Timed samples waiting for their tick.
    pub fn queued(&self) -> usize {
        self.queue.len()
    }
    /// Host microseconds before which timed samples are refused.
    pub fn input_epoch_us(&self) -> u64 {
        self.epoch_us
    }
    /// The pause reason, if paused.
    pub fn paused(&self) -> Option<Pause> {
        self.paused
    }
    /// The recovery gate. Its epoch is what the recovery methods expect.
    pub fn gate(&self) -> &Gate {
        &self.gate
    }
    /// Presentation fraction of the next tick at the latest advance, in
    /// millionths. Host-only: for interpolation, never for rules.
    pub fn alpha(&self) -> u32 {
        self.alpha
    }
    /// Host diagnostics.
    pub fn counters(&self) -> &Counters {
        &self.counters
    }
    /// The device mapper, for host UI that reads its state.
    pub fn mapper(&self) -> &G::Mapper {
        &self.mapper
    }
    /// The device mapper. A host may feed it directly while paused (menu
    /// navigation, say) and drop what it maps: the mapper is cleared at
    /// every epoch start, so nothing mapped this way reaches a tick.
    pub fn mapper_mut(&mut self) -> &mut G::Mapper {
        &mut self.mapper
    }
    /// Committed batches kept for the recording, as `(tick, commands)`.
    pub fn batches(&self) -> &[(u64, Vec<G::Command>)] {
        &self.batches
    }
    /// Whether [`Config::record_limit`] was exceeded.
    pub fn truncated(&self) -> bool {
        self.truncated
    }
    /// The digest chain fault, if one stopped the session.
    pub fn fault(&self) -> Option<&aion_replay::Error> {
        self.fault.as_ref()
    }

    /// Re-anchor the clock at `now_us` before the first tick, for a host
    /// that creates the session before its first frame. Samples already
    /// queued still belong to tick 1. Returns false, changing nothing, once
    /// a tick is committed or while paused or recovering.
    pub fn start_clock(&mut self, now_us: u64) -> bool {
        if self.tick() != 0 || self.paused.is_some() || !self.gate.accepts_input() {
            return false;
        }
        self.clock = Timeline::new(self.config.rate, now_us, 0);
        self.last_us = now_us;
        self.seen_us = self.seen_us.max(now_us);
        true
    }

    /// Queue an untimed command for the next tick and preview it.
    ///
    /// Accepted while paused (a paused edit). Refused with
    /// [`Refused::Suspended`] during recovery, and with [`Refused::Full`]
    /// (the overflow rule) when the next tick already holds
    /// [`Controls::PENDING`] commands.
    pub fn submit(&mut self, command: G::Command) -> Result<(), Refused> {
        self.ready()?;
        if self.pending.len() >= G::PENDING {
            return Err(self.overflow(self.seen_us));
        }
        self.unrested = true;
        self.accept(command);
        Ok(())
    }

    /// Queue a timed device change from `source` stamped `at_us`, observed
    /// at host time `now_us`. It is mapped to commands when its tick commits.
    ///
    /// A stamp after `now_us` is clamped to it; a stamp behind the source's
    /// previous one is clamped forward (both counted). Refused while
    /// recovering or paused, for an old epoch or an invalid source, and with
    /// [`Refused::Full`] (the overflow rule) when `QUEUE` samples wait.
    pub fn push(
        &mut self,
        source: usize,
        at_us: u64,
        now_us: u64,
        change: Change<G>,
    ) -> Result<(), Refused> {
        self.ready()?;
        if let Some(p) = self.paused {
            return Err(Refused::Paused(p));
        }
        self.seen_us = self.seen_us.max(now_us);
        let at = if at_us > now_us {
            self.counters.clamps += 1;
            now_us
        } else {
            at_us
        };
        if at >= self.epoch_us && at < self.clock.cutoff(self.tick()) {
            self.counters.late += 1;
        }
        match self.queue.push(source, at, change) {
            Ok(clamped) => {
                self.counters.clamps += u64::from(clamped);
                self.counters.samples += 1;
                self.counters.peak_queue = self.counters.peak_queue.max(self.queue.len());
                Ok(())
            }
            Err(Rejected::OldEpoch) => {
                self.counters.stale += 1;
                Err(Refused::OldEpoch)
            }
            Err(Rejected::InvalidSource) => {
                self.counters.invalid += 1;
                Err(Refused::InvalidSource)
            }
            Err(Rejected::Full) => Err(self.overflow(now_us)),
        }
    }

    /// Commit every tick the clock has completed at `now_us`. Returns how
    /// many ticks were committed.
    ///
    /// Refused while recovering or paused. A gap longer than
    /// [`Config::max_gap_us`] since the previous advance pauses with
    /// [`Pause::Stall`] instead of catching up.
    pub fn advance(&mut self, now_us: u64) -> Result<u64, Refused> {
        self.advance_with(now_us, &mut ())
    }

    /// [`advance`](Self::advance) with per-tick [`Hooks`]: sealed script
    /// commands for each tick and an observer of each committed tick.
    pub fn advance_with(&mut self, now_us: u64, hooks: &mut impl Hooks<G>) -> Result<u64, Refused> {
        self.events.clear();
        self.ready()?;
        if let Some(p) = self.paused {
            return Err(Refused::Paused(p));
        }
        let now = now_us.max(self.last_us);
        self.seen_us = self.seen_us.max(now);
        if now - self.last_us > self.config.max_gap_us {
            self.counters.stalls += 1;
            self.halt(Pause::Stall, now);
            return Err(Refused::Paused(Pause::Stall));
        }
        self.last_us = now;
        self.alpha = self.clock.fraction(now);
        let target = self.clock.through(now);
        let mut ticks = 0;
        while self.tick() < target {
            let cutoff = self.clock.cutoff(self.tick().saturating_add(1));
            self.commit_next(cutoff, now, hooks, false)?;
            ticks += 1;
        }
        Ok(ticks)
    }

    /// Commit the next tick now, whatever the clock says: a frame advance
    /// while paused, or a headless host without a clock. Timed samples due
    /// by the tick's cutoff join it. Refused only while recovering.
    pub fn step(&mut self) -> Result<(), Refused> {
        self.step_with(&mut ())
    }

    /// [`step`](Self::step) with per-tick [`Hooks`]. Playing a recorded
    /// [`Tape`] in a fresh session is `step_with(&mut tape)` once per tick.
    pub fn step_with(&mut self, hooks: &mut impl Hooks<G>) -> Result<(), Refused> {
        self.events.clear();
        self.ready()?;
        let cutoff = self.clock.cutoff(self.tick().saturating_add(1));
        self.commit_next(cutoff, self.seen_us, hooks, false)
    }

    /// Pause for `reason` at `now_us`. The clock stops and the timed input
    /// epoch ends: queued samples are discarded and the mapper is cleared.
    /// When a device sample was mapped since the last rest, the game's rest
    /// commands are appended to the next tick, because
    /// releases during the pause are not observed. Untimed commands keep
    /// flowing as previewed edits, so they are not rested. Pausing a paused
    /// session only changes the reason. Refused only after a fault.
    pub fn pause(&mut self, reason: Pause, now_us: u64) -> Result<(), Refused> {
        if let Some(e) = &self.fault {
            return Err(Refused::Fault(e.clone()));
        }
        if self.paused.is_some() {
            self.paused = Some(reason);
            return Ok(());
        }
        self.halt(reason, now_us.max(self.last_us));
        Ok(())
    }

    /// Leave a pause at `now_us`: a new input epoch, the clock re-anchored at
    /// the committed tick with no debt for the paused time, and the mapper
    /// cleared. Pending edits commit on the next tick. Returns false,
    /// changing nothing, when not paused.
    pub fn unpause(&mut self, now_us: u64) -> bool {
        if self.paused.take().is_none() {
            return false;
        }
        self.reanchor(now_us);
        true
    }

    /// Focus or visibility was lost at host time `at_us`, noticed at
    /// `now_us`. Commits every tick through the one containing `at_us`, using
    /// only samples stamped at or before it; the last of those ticks also
    /// receives the rest commands when a device sample was mapped since the
    /// last rest. Then pauses with [`Pause::Focus`].
    /// After a gap longer than [`Config::max_gap_us`] nothing is committed
    /// and the session just pauses. Returns how many ticks were committed.
    pub fn interrupt(&mut self, at_us: u64, now_us: u64) -> Result<u64, Refused> {
        self.interrupt_with(at_us, now_us, &mut ())
    }

    /// [`interrupt`](Self::interrupt) with per-tick [`Hooks`].
    pub fn interrupt_with(
        &mut self,
        at_us: u64,
        now_us: u64,
        hooks: &mut impl Hooks<G>,
    ) -> Result<u64, Refused> {
        self.events.clear();
        self.ready()?;
        if let Some(p) = self.paused {
            return Err(Refused::Paused(p));
        }
        let now = now_us.max(self.last_us);
        self.seen_us = self.seen_us.max(now);
        if now - self.last_us > self.config.max_gap_us {
            self.halt(Pause::Focus, now);
            return Ok(0);
        }
        let at = at_us.clamp(self.last_us, now);
        let through = self.clock.through(at).saturating_add(1);
        let mut ticks = 0;
        while self.tick() < through {
            let next = self.tick().saturating_add(1);
            let last = next == through;
            let cutoff = if last { at } else { self.clock.cutoff(next) };
            self.commit_next(cutoff, now, hooks, last)?;
            ticks += 1;
        }
        self.halt(Pause::Focus, now);
        Ok(ticks)
    }

    /// A device or context loss for `epoch` at host time `now_us` (which only
    /// paces the gate's retry budget). Freezes input and stepping and starts
    /// a new recovery epoch. When the loss interrupts live play, the timed
    /// input epoch ends and, if any command entered the simulation since the
    /// last rest, the rest commands are appended to the next tick. `None`,
    /// with nothing changed, for a stale epoch, an exhausted gate or a fault.
    pub fn lost(&mut self, epoch: Epoch, now_us: u64) -> Option<Loss> {
        if self.fault.is_some() {
            return None;
        }
        let ticket = self.gate.lost(epoch, self.tick(), now_us / 1000)?;
        self.seen_us = self.seen_us.max(now_us);
        let (mut rested, mut discarded) = (0, 0);
        if ticket.reconcile_input {
            discarded = self.end_epoch(now_us);
            if self.unrested {
                rested = self.rest();
            }
        }
        Some(Loss {
            ticket,
            rested,
            discarded,
        })
    }
    /// The host redrew the frozen tick after the loss that started `epoch`.
    /// `tick` must be [`Loss::ticket`]'s sealed tick. Returns false, changing
    /// nothing, for another epoch or tick or when not waiting for a frame.
    pub fn frame_ready(&mut self, epoch: Epoch, tick: u64) -> bool {
        self.gate.frame_ready(epoch, tick)
    }
    /// Make input and stepping live again at `now_us` after
    /// [`frame_ready`](Self::frame_ready) for the same `epoch`: a new input
    /// epoch and a re-anchored clock with no debt for the lost time. Pending
    /// commands, rest included, commit on the next tick. Returns false,
    /// changing nothing, otherwise.
    pub fn resume(&mut self, epoch: Epoch, now_us: u64) -> bool {
        if !self.gate.resume(epoch) {
            return false;
        }
        self.reanchor(now_us);
        true
    }
    /// Give up recovering `epoch`: the session stays frozen on its committed
    /// tick (inspect only); digest and recording stay readable. Returns
    /// false, changing nothing, for a stale epoch or a live gate.
    pub fn exhausted(&mut self, epoch: Epoch) -> bool {
        self.gate.exhausted(epoch)
    }

    /// The committed commands as a tape through the committed tick.
    pub fn tape(&self) -> Result<Tape<G::Command>, RecordError> {
        if self.truncated {
            return Err(RecordError::Truncated);
        }
        Ok(Tape::new(self.tick(), self.batches.clone())?)
    }
    /// Rebuild a verified recording of the committed ticks by replaying the
    /// recorded commands from the initial state. Fails when the recording was
    /// truncated or the replay does not reach the live digest.
    pub fn recording(&self) -> Result<Recording<G::State, G::Command>, RecordError> {
        let recording =
            aion_replay::record::<G>(self.initial.clone(), self.tape()?, self.config.save_every)?;
        let (live, replayed) = (self.digest(), recording.final_digest());
        if live != replayed {
            return Err(RecordError::Mismatch { live, replayed });
        }
        Ok(recording)
    }

    fn ready(&self) -> Result<(), Refused> {
        if let Some(e) = &self.fault {
            return Err(Refused::Fault(e.clone()));
        }
        if !self.gate.accepts_input() {
            return Err(Refused::Suspended);
        }
        Ok(())
    }

    /// Rebuild the preview after commands were appended without previewing.
    fn sync_preview(&mut self) {
        if !self.preview_stale {
            return;
        }
        self.preview.clone_from(self.runtime.state());
        self.preview_events.clear();
        for command in &self.pending {
            G::preview(&mut self.preview, command, &mut self.preview_events);
        }
        self.preview_stale = false;
    }

    /// Append a command to the pending tick and preview it.
    fn accept(&mut self, command: G::Command) {
        self.sync_preview();
        if self.pending.is_empty() {
            self.preview.clone_from(self.runtime.state());
            self.preview_events.clear();
        }
        G::preview(&mut self.preview, &command, &mut self.preview_events);
        self.pending.push(command);
        self.counters.peak_pending = self.counters.peak_pending.max(self.pending.len());
    }

    /// Append the game's rest commands, whatever the pending length.
    fn rest(&mut self) -> usize {
        self.sync_preview();
        let mut commands = Vec::new();
        let state = if self.pending.is_empty() {
            self.runtime.state()
        } else {
            &self.preview
        };
        G::rest(state, &mut commands);
        let rested = commands.len();
        for command in commands {
            self.accept(command);
        }
        self.unrested = false;
        self.unrested_timed = false;
        self.counters.rests += 1;
        rested
    }

    /// End the timed input epoch at `now_us`. Returns the discarded samples.
    fn end_epoch(&mut self, now_us: u64) -> usize {
        let discarded = self.queue.len();
        let origin = now_us.max(self.epoch_us);
        self.queue.reset(origin);
        self.epoch_us = origin;
        self.mapper.clear();
        self.counters.discarded += discarded as u64;
        discarded
    }

    /// The overflow rule. Returns the refusal for the input that did not fit.
    fn overflow(&mut self, now_us: u64) -> Refused {
        let discarded = self.end_epoch(now_us);
        if self.unrested {
            self.rest();
        }
        self.counters.overflows += 1;
        Refused::Full { discarded }
    }

    /// Pause: end the timed epoch and rest device-held controls.
    fn halt(&mut self, reason: Pause, now_us: u64) {
        self.end_epoch(now_us);
        if self.unrested_timed {
            self.rest();
        }
        self.paused = Some(reason);
    }

    fn reanchor(&mut self, now_us: u64) {
        let now = now_us.max(self.last_us);
        self.clock = Timeline::new(self.config.rate, now, self.tick());
        self.last_us = now;
        self.seen_us = self.seen_us.max(now);
        self.alpha = 0;
        self.end_epoch(now);
    }

    /// Map the samples due by `cutoff_us`, append the script, optionally end
    /// the timed epoch with a rest (`close`), and commit.
    fn commit_next(
        &mut self,
        cutoff_us: u64,
        now_us: u64,
        hooks: &mut impl Hooks<G>,
        close: bool,
    ) -> Result<(), Refused> {
        let tick = self.tick().saturating_add(1);
        while let Some(sample) = self.queue.pop_through(cutoff_us) {
            let (len, last) = (self.pending.len(), self.pending.last().cloned());
            self.mapper.map(sample.change, &mut self.pending);
            if self.pending.len() > G::PENDING.max(len) {
                // Refuse the sample whole: undo its appends and any amendment.
                self.pending.truncate(len);
                if let (Some(slot), Some(last)) = (self.pending.last_mut(), last) {
                    *slot = last;
                }
                self.overflow(now_us);
                break;
            }
            // The mapper may have amended a command, so any mapped sample
            // counts as input since the last rest.
            self.unrested = true;
            self.unrested_timed = true;
            self.preview_stale = true;
            self.counters.peak_pending = self.counters.peak_pending.max(self.pending.len());
        }
        self.scratch.clear();
        hooks.script(tick, &mut self.scratch);
        if !self.scratch.is_empty() {
            self.unrested = true;
            self.pending.append(&mut self.scratch);
            self.preview_stale = true;
            self.counters.peak_pending = self.counters.peak_pending.max(self.pending.len());
        }
        if close {
            self.end_epoch(now_us);
            if self.unrested_timed {
                self.rest();
            }
        }
        self.commit(tick)?;
        hooks.committed(tick, self.runtime.state(), self.runtime.events());
        Ok(())
    }

    fn commit(&mut self, tick: u64) -> Result<(), Refused> {
        self.runtime.step(&self.pending);
        if let Err(e) = self.chain.observe(&self.runtime, &self.pending) {
            self.fault = Some(e.clone());
            return Err(Refused::Fault(e));
        }
        for event in self.runtime.events() {
            self.events.push((tick, event.clone()));
        }
        if !self.pending.is_empty() && !self.truncated {
            match self.recorded.checked_add(self.pending.len()) {
                Some(total) if total <= self.config.record_limit => {
                    self.recorded = total;
                    let capacity = self.pending.capacity();
                    let batch = std::mem::replace(&mut self.pending, Vec::with_capacity(capacity));
                    self.batches.push((tick, batch));
                }
                _ => self.truncated = true,
            }
        }
        self.pending.clear();
        self.preview_stale = false;
        Ok(())
    }
}
