use crate::input::{Input, Pending, Timed, Untimed};
use crate::{
    Config, Controls, Counters, Hooks, Loss, Mapper, Pause, Progress, RecordError, Refused,
};
use aion_core::Runtime;
use aion_input::{Rejected, Timeline};
use aion_recovery::{Epoch, Gate, Phase};
use aion_replay::{Chain, Digest, Recording, Tape};
use core::num::NonZeroU32;

struct Clock {
    line: Timeline,
    last_us: u64,
    alpha: u32,
}

impl Clock {
    fn new(rate: NonZeroU32, origin_us: u64, tick: u64) -> Self {
        Self {
            line: Timeline::new(rate, origin_us, tick),
            last_us: origin_us,
            alpha: 0,
        }
    }
}

enum Life {
    Running(Clock),
    Paused(Pause),
    Lost(Option<Pause>),
    Faulted(aion_replay::Error),
}

struct View<S, E> {
    state: S,
    events: Vec<E>,
    stale: bool,
    frozen: bool,
}

struct Record<C> {
    batches: Vec<(u64, Vec<C>)>,
    recorded: usize,
    truncated: bool,
}

pub struct Session<G: Controls, I, H> {
    config: Config,
    rate: NonZeroU32,
    runtime: Runtime<G>,
    initial: G::State,
    chain: Chain,
    gate: Gate,
    life: Life,
    input: I,
    hooks: H,
    pending: Pending<G::Command>,
    view: View<G::State, G::Event>,
    spare: Vec<G::Command>,
    events: Vec<(u64, G::Event)>,
    record: Record<G::Command>,
    counters: Counters,
}

impl<G: Controls, I: Input<G::Command>, H: Hooks<G>> Session<G, I, H> {
    pub fn new(
        initial: G::State,
        now_us: u64,
        config: Config,
        mut input: I,
        hooks: H,
    ) -> Result<Self, aion_replay::Error> {
        const {
            assert!(G::TICK_HZ != 0, "a session needs a nonzero tick rate");
            assert!(G::PENDING > 0, "a tick must accept at least one command");
        }
        let runtime = Runtime::<G>::new(initial.clone());
        let chain = Chain::new(&runtime)?;
        let mut spare = Vec::new();
        G::rest(&initial, &[], &mut spare);
        let owed = !spare.is_empty();
        spare.clear();
        input.start(now_us);
        Ok(Self {
            config,
            rate: config.rate,
            view: View {
                state: initial.clone(),
                events: Vec::new(),
                stale: false,
                frozen: false,
            },
            runtime,
            initial,
            chain,
            gate: Gate::new(),
            life: Life::Running(Clock::new(config.rate, now_us, 0)),
            input,
            hooks,
            pending: Pending {
                list: Vec::new(),
                sealed: 0,
                owed,
            },
            spare,
            events: Vec::new(),
            record: Record {
                batches: Vec::new(),
                recorded: 0,
                truncated: false,
            },
            counters: Counters::default(),
        })
    }

    pub fn tick(&self) -> u64 {
        self.runtime.tick()
    }
    pub fn state(&self) -> &G::State {
        self.runtime.state()
    }
    pub fn digest(&self) -> Digest {
        self.chain.digest()
    }
    pub fn pending(&self) -> &[G::Command] {
        &self.pending.list
    }
    pub fn shown(&self) -> (&G::State, &[G::Event]) {
        let live = matches!(self.life, Life::Running(_) | Life::Paused(_));
        if !live || self.view.frozen {
            (self.runtime.state(), &[])
        } else if self.pending.list.is_empty() {
            (self.runtime.state(), self.runtime.events())
        } else {
            (&self.view.state, &self.view.events)
        }
    }
    pub fn events(&self) -> &[(u64, G::Event)] {
        &self.events
    }
    pub fn paused(&self) -> Option<Pause> {
        match self.life {
            Life::Paused(p) => Some(p),
            Life::Lost(p) => p,
            Life::Running(_) | Life::Faulted(_) => None,
        }
    }
    pub fn gate(&self) -> &Gate {
        &self.gate
    }
    pub fn alpha(&self) -> u32 {
        match &self.life {
            Life::Running(c) => c.alpha,
            _ => 0,
        }
    }
    pub fn counters(&self) -> &Counters {
        &self.counters
    }
    pub fn batches(&self) -> &[(u64, Vec<G::Command>)] {
        &self.record.batches
    }
    pub fn truncated(&self) -> bool {
        self.record.truncated
    }
    pub fn hooks(&self) -> &H {
        &self.hooks
    }
    pub fn hooks_mut(&mut self) -> &mut H {
        &mut self.hooks
    }

    pub fn recording(&self) -> Result<Recording<G::State, G::Command>, RecordError> {
        if self.record.truncated {
            return Err(RecordError::Truncated);
        }
        let tape = Tape::new(self.tick(), self.record.batches.clone())?;
        let recording =
            aion_replay::record::<G>(self.initial.clone(), tape, self.config.save_every)?;
        let (live, replayed) = (self.digest(), recording.final_digest());
        if live != replayed {
            return Err(RecordError::Mismatch { live, replayed });
        }
        Ok(recording)
    }

    pub fn start_clock(&mut self, now_us: u64) -> bool {
        if self.tick() != 0 || !self.gate.accepts_input() {
            return false;
        }
        let Life::Running(clock) = &mut self.life else {
            return false;
        };
        *clock = Clock::new(self.rate, now_us, 0);
        true
    }

    pub fn advance(&mut self, now_us: u64) -> Result<Progress, Refused> {
        let last_us = self.running()?.last_us;
        let now = now_us.max(last_us);
        if now - last_us > self.config.max_gap_us {
            self.events.clear();
            self.counters.stalls += 1;
            self.halt(Pause::Stall, now);
            return Ok(Progress::default());
        }
        let Life::Running(clock) = &mut self.life else {
            return Err(Refused::Suspended);
        };
        clock.last_us = now;
        clock.alpha = clock.line.fraction(now);
        let target = clock.line.through(now);
        self.events.clear();
        self.run(target, None)
    }

    pub fn step(&mut self) -> Result<Progress, Refused> {
        self.ready()?;
        self.events.clear();
        self.run(self.tick().saturating_add(1), None)
    }

    pub fn set_rate(&mut self, rate: NonZeroU32, now_us: u64) -> Result<Progress, Refused> {
        if let Life::Faulted(e) = &self.life {
            return Err(Refused::Fault(e.clone()));
        }
        let progress = match self.life {
            Life::Running(_) => self.advance(now_us)?,
            _ => Progress::default(),
        };
        self.rate = rate;
        let tick = self.tick();
        if let Life::Running(clock) = &mut self.life {
            let now = clock.last_us;
            let origin = if clock.line.through(now) == tick {
                now.saturating_sub(u64::from(clock.line.fraction(now)) / u64::from(rate.get()))
            } else {
                now
            };
            clock.line = Timeline::new(rate, origin, tick);
            clock.alpha = clock.line.fraction(now);
        }
        Ok(progress)
    }

    pub fn pause(&mut self, reason: Pause, at_us: u64) -> Result<Progress, Refused> {
        let (last_us, target) = match &mut self.life {
            Life::Faulted(e) => return Err(Refused::Fault(e.clone())),
            Life::Paused(p) | Life::Lost(Some(p)) => {
                *p = reason;
                return Ok(Progress::default());
            }
            Life::Lost(p) => {
                *p = Some(reason);
                return Ok(Progress::default());
            }
            Life::Running(clock) => (clock.last_us, clock.line.through(at_us)),
        };
        self.events.clear();
        let progress = if at_us > last_us && at_us - last_us <= self.config.max_gap_us {
            self.run(target, None)?
        } else {
            Progress::default()
        };
        self.halt(reason, at_us);
        Ok(progress)
    }

    pub fn unpause(&mut self, now_us: u64) -> bool {
        match self.life {
            Life::Paused(_) => {
                self.reanchor(now_us);
                true
            }
            Life::Lost(Some(_)) => {
                self.life = Life::Lost(None);
                true
            }
            Life::Running(_) | Life::Lost(None) | Life::Faulted(_) => false,
        }
    }

    pub fn lost(&mut self, epoch: Epoch, at_us: u64) -> Result<Loss, Refused> {
        if let Life::Faulted(e) = &self.life {
            return Err(Refused::Fault(e.clone()));
        }
        if epoch != self.gate.epoch() {
            return Err(Refused::OldEpoch);
        }
        if self.gate.phase() == Phase::InspectOnly {
            return Err(Refused::Suspended);
        }
        let mut progress = Progress::default();
        if let Life::Running(clock) = &self.life {
            let (last_us, target) = (clock.last_us, clock.line.through(at_us));
            self.events.clear();
            if at_us > last_us && at_us - last_us <= self.config.max_gap_us {
                progress = self.run(target, None)?;
            }
        }
        let ticket = self
            .gate
            .lost(epoch, self.tick(), at_us / 1000)
            .ok_or(Refused::OldEpoch)?;
        let mut rested = 0;
        if ticket.reconcile_input {
            self.counters.discarded += self.input.end_epoch(at_us) as u64;
            rested = self.rest();
        }
        self.life = match std::mem::replace(&mut self.life, Life::Lost(None)) {
            Life::Paused(p) => Life::Lost(Some(p)),
            Life::Lost(p) => Life::Lost(p),
            Life::Running(_) | Life::Faulted(_) => Life::Lost(None),
        };
        self.view.frozen = true;
        Ok(Loss {
            ticket,
            rested,
            progress,
        })
    }

    pub fn frame_ready(&mut self, epoch: Epoch, tick: u64) -> bool {
        !matches!(self.life, Life::Faulted(_)) && self.gate.frame_ready(epoch, tick)
    }

    pub fn resume(&mut self, epoch: Epoch, now_us: u64) -> bool {
        let Life::Lost(paused) = self.life else {
            return false;
        };
        if !self.gate.resume(epoch) {
            return false;
        }
        match paused {
            Some(p) => self.life = Life::Paused(p),
            None => self.reanchor(now_us),
        }
        true
    }

    pub fn exhausted(&mut self, epoch: Epoch) -> bool {
        !matches!(self.life, Life::Faulted(_)) && self.gate.exhausted(epoch)
    }

    fn ready(&self) -> Result<(), Refused> {
        match &self.life {
            Life::Faulted(e) => Err(Refused::Fault(e.clone())),
            Life::Lost(_) => Err(Refused::Suspended),
            Life::Running(_) | Life::Paused(_) => Ok(()),
        }
    }

    fn running(&self) -> Result<&Clock, Refused> {
        self.ready()?;
        match &self.life {
            Life::Running(clock) => Ok(clock),
            Life::Paused(p) => Err(Refused::Paused(*p)),
            Life::Lost(_) | Life::Faulted(_) => Err(Refused::Suspended),
        }
    }

    fn cutoff(&self, tick: u64) -> u64 {
        match &self.life {
            Life::Running(clock) => clock.line.cutoff(tick),
            _ => 0,
        }
    }

    fn halt(&mut self, reason: Pause, at_us: u64) {
        self.counters.discarded += self.input.end_epoch(at_us) as u64;
        if I::RESTS_ON_PAUSE {
            self.rest();
        }
        self.life = Life::Paused(reason);
    }

    fn reanchor(&mut self, now_us: u64) {
        let origin = now_us.max(self.input.floor_us());
        self.counters.discarded += self.input.end_epoch(origin) as u64;
        self.life = Life::Running(Clock::new(self.rate, origin, self.tick()));
    }

    fn overflow(&mut self, discarded: usize) -> Refused {
        self.counters.overflows += 1;
        self.counters.discarded += discarded as u64;
        self.rest();
        Refused::Full { discarded }
    }

    fn sync_view(&mut self) {
        if !self.view.stale {
            return;
        }
        self.view.state.clone_from(self.runtime.state());
        for command in &self.pending.list {
            self.view.events.clear();
            G::preview(&mut self.view.state, command, &mut self.view.events);
        }
        self.view.stale = false;
    }

    fn accept(&mut self, command: G::Command) {
        if self.pending.list.is_empty() {
            self.view.state.clone_from(self.runtime.state());
            self.view.stale = false;
        } else {
            self.sync_view();
        }
        self.view.events.clear();
        G::preview(&mut self.view.state, &command, &mut self.view.events);
        self.view.frozen = false;
        self.pending.list.push(command);
        self.counters.peak_pending = self.counters.peak_pending.max(self.pending.list.len());
    }

    fn rest(&mut self) -> usize {
        if !self.pending.owed {
            return 0;
        }
        self.sync_view();
        let mut commands = std::mem::take(&mut self.spare);
        let state = if self.pending.list.is_empty() {
            self.runtime.state()
        } else {
            &self.view.state
        };
        G::rest(
            state,
            &self.pending.list[self.pending.sealed..],
            &mut commands,
        );
        let rested = commands.len();
        for command in commands.drain(..) {
            self.accept(command);
        }
        self.spare = commands;
        self.pending.sealed = self.pending.list.len();
        self.pending.owed = false;
        if rested > 0 {
            self.counters.rests += 1;
        }
        rested
    }

    fn run(&mut self, target: u64, close: Option<u64>) -> Result<Progress, Refused> {
        let mut progress = Progress::default();
        while self.tick() < target {
            let tick = self.tick() + 1;
            let last = tick == target;
            let (cutoff, closing) = match close {
                Some(at) if last => (at, true),
                _ => (self.cutoff(tick), false),
            };
            let drained = self.input.drain(cutoff, &mut self.pending, G::PENDING);
            if drained.changed {
                self.view.stale = true;
                self.counters.peak_pending =
                    self.counters.peak_pending.max(self.pending.list.len());
            }
            if let Some(dropped) = drained.overflow {
                progress.dropped += dropped;
                self.overflow(dropped);
            }
            if closing {
                self.counters.discarded += self.input.end_epoch(cutoff) as u64;
                self.rest();
            }
            self.commit(tick, last)?;
            progress.ticks += 1;
        }
        Ok(progress)
    }

    fn commit(&mut self, tick: u64, last: bool) -> Result<(), Refused> {
        let live = self.pending.list.len();
        self.hooks.script(tick, &mut self.spare);
        self.pending.list.append(&mut self.spare);
        let mut next = Runtime::<G>::from_checkpoint(self.tick(), self.runtime.state().clone());
        next.step(&self.pending.list);
        if let Err(e) = self.chain.observe(&next, &self.pending.list) {
            self.pending.list.truncate(live);
            self.life = Life::Faulted(e.clone());
            return Err(Refused::Fault(e));
        }
        self.runtime = next;
        self.counters.peak_pending = self.counters.peak_pending.max(self.pending.list.len());
        for event in self.runtime.events() {
            self.events.push((tick, event.clone()));
        }
        if !self.pending.list.is_empty() && !self.record.truncated {
            match self.record.recorded.checked_add(self.pending.list.len()) {
                Some(total) if total <= self.config.record_limit => {
                    self.record.recorded = total;
                    self.record.batches.push((tick, self.pending.list.clone()));
                }
                _ => self.record.truncated = true,
            }
        }
        self.pending.list.clear();
        self.pending.sealed = 0;
        self.view.stale = false;
        self.view.frozen = false;
        self.hooks
            .committed(tick, self.runtime.state(), self.runtime.events(), last);
        Ok(())
    }
}

impl<G: Controls, H: Hooks<G>> Session<G, Untimed, H> {
    pub fn submit(&mut self, command: G::Command) -> Result<(), Refused> {
        self.ready()?;
        if self.pending.list.len() >= G::PENDING {
            return Err(self.overflow(0));
        }
        self.accept(command);
        self.pending.owed = true;
        Ok(())
    }
}

impl<G, M, const QUEUE: usize, const SOURCES: usize, H> Session<G, Timed<M, QUEUE, SOURCES>, H>
where
    G: Controls,
    M: Mapper<Command = G::Command>,
    H: Hooks<G>,
{
    pub fn push(
        &mut self,
        source: usize,
        at_us: u64,
        now_us: u64,
        change: M::Change,
    ) -> Result<(), Refused> {
        let sealed_us = self.running()?.line.cutoff(self.tick());
        let at = at_us.min(now_us);
        if at < self.input.epoch_us {
            return Err(Refused::OldEpoch);
        }
        let late = at < sealed_us;
        match self.input.queue.push(source, at, change) {
            Ok(clamped) => {
                self.counters.samples += 1;
                self.counters.clamps += u64::from(at_us > now_us) + u64::from(clamped);
                self.counters.late += u64::from(late);
                self.counters.peak_queue = self.counters.peak_queue.max(self.input.queue.len());
                Ok(())
            }
            Err(Rejected::OldEpoch) => Err(Refused::OldEpoch),
            Err(Rejected::InvalidSource) => Err(Refused::InvalidSource),
            Err(Rejected::Full) => {
                let discarded = self.input.end_epoch(now_us);
                Err(self.overflow(discarded))
            }
        }
    }

    pub fn interrupt(&mut self, at_us: u64, now_us: u64) -> Result<Progress, Refused> {
        let clock = self.running()?;
        let at = at_us.min(now_us);
        if at < self.input.epoch_us {
            return Err(Refused::OldEpoch);
        }
        let stalled = at.saturating_sub(clock.last_us) > self.config.max_gap_us;
        let through = clock.line.through(at);
        let first = if clock.line.cutoff(through) == at {
            through
        } else {
            through.saturating_add(1)
        };
        let target = first.max(self.tick().saturating_add(1));
        self.events.clear();
        if stalled {
            self.halt(Pause::Focus, at);
            return Ok(Progress::default());
        }
        let progress = self.run(target, Some(at))?;
        self.life = Life::Paused(Pause::Focus);
        Ok(progress)
    }

    pub fn mapper(&self) -> &M {
        &self.input.mapper
    }
    pub fn mapper_mut(&mut self) -> &mut M {
        &mut self.input.mapper
    }
    pub fn input_epoch_us(&self) -> u64 {
        self.input.epoch_us
    }
}
