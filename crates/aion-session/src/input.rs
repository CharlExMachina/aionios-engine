use aion_core::replay::Tape;
use aion_input::Queue;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    Continue,
    Stop,
}

pub trait Mapper {
    type Command;
    type Change;
    fn map(&mut self, change: Self::Change, commands: &mut Commands<'_, Self::Command>) -> Flow;
    fn clear(&mut self);
}

pub trait Script<C> {
    fn commands(&self, tick: u64, out: &mut Vec<C>);
}

impl<C: Clone> Script<C> for Tape<C> {
    fn commands(&self, tick: u64, out: &mut Vec<C>) {
        out.extend_from_slice(self.at(tick));
    }
}

pub struct Live;

pub struct Played<T>(pub T);

pub struct Commands<'a, C> {
    list: &'a mut Vec<C>,
    sealed: usize,
    before: usize,
    saved: Option<C>,
    changed: bool,
}

impl<'a, C: Clone> Commands<'a, C> {
    pub fn new(list: &'a mut Vec<C>) -> Self {
        Self::open(list, 0)
    }
    fn open(list: &'a mut Vec<C>, sealed: usize) -> Self {
        let before = list.len();
        Self {
            list,
            sealed,
            before,
            saved: None,
            changed: false,
        }
    }
    pub fn push(&mut self, command: C) {
        self.list.push(command);
        self.changed = true;
    }
    pub fn last_mut(&mut self) -> Option<&mut C> {
        let len = self.list.len();
        if len <= self.sealed {
            return None;
        }
        if len == self.before && self.saved.is_none() {
            self.saved = self.list.last().cloned();
        }
        self.changed = true;
        self.list.last_mut()
    }
    fn undo(self) {
        self.list.truncate(self.before);
        if let (Some(saved), Some(last)) = (self.saved, self.list.last_mut()) {
            *last = saved;
        }
    }
}

pub struct Pending<C> {
    pub list: Vec<C>,
    pub sealed: usize,
    pub owed: bool,
}

pub struct Drained {
    pub changed: bool,
    pub overflow: Option<usize>,
    pub stop: Option<u64>,
}

pub trait Source<C> {
    const LIVE: bool;
    fn script(&self, tick: u64, out: &mut Vec<C>);
}

impl<C> Source<C> for Live {
    const LIVE: bool = true;
    fn script(&self, _: u64, _: &mut Vec<C>) {}
}

impl<C, T: Script<C>> Source<C> for Played<T> {
    const LIVE: bool = false;
    fn script(&self, tick: u64, out: &mut Vec<C>) {
        self.0.commands(tick, out);
    }
}

pub trait Input<C> {
    const LIVE: bool;
    const RESTS_ON_PAUSE: bool;
    fn start(&mut self, at_us: u64);
    fn floor_us(&self) -> u64;
    fn drain(&mut self, cutoff_us: u64, pending: &mut Pending<C>, cap: usize) -> Drained;
    fn end_epoch(&mut self, at_us: u64) -> usize;
    fn script(&self, tick: u64, out: &mut Vec<C>);
}

const IDLE: Drained = Drained {
    changed: false,
    overflow: None,
    stop: None,
};

pub struct Untimed;

impl<C> Input<C> for Untimed {
    const LIVE: bool = true;
    const RESTS_ON_PAUSE: bool = false;
    fn start(&mut self, _: u64) {}
    fn floor_us(&self) -> u64 {
        0
    }
    fn drain(&mut self, _: u64, _: &mut Pending<C>, _: usize) -> Drained {
        IDLE
    }
    fn end_epoch(&mut self, _: u64) -> usize {
        0
    }
    fn script(&self, _: u64, _: &mut Vec<C>) {}
}

impl<C, T: Script<C>> Input<C> for Played<T> {
    const LIVE: bool = false;
    const RESTS_ON_PAUSE: bool = false;
    fn start(&mut self, _: u64) {}
    fn floor_us(&self) -> u64 {
        0
    }
    fn drain(&mut self, _: u64, _: &mut Pending<C>, _: usize) -> Drained {
        IDLE
    }
    fn end_epoch(&mut self, _: u64) -> usize {
        0
    }
    fn script(&self, tick: u64, out: &mut Vec<C>) {
        self.0.commands(tick, out);
    }
}

pub struct Timed<M: Mapper, const QUEUE: usize, const SOURCES: usize, P = Live> {
    pub(crate) queue: Box<Queue<M::Change, QUEUE, SOURCES>>,
    pub(crate) mapper: M,
    pub(crate) epoch_us: u64,
    source: P,
    scratch: Vec<M::Command>,
}

impl<M: Mapper, const QUEUE: usize, const SOURCES: usize> Timed<M, QUEUE, SOURCES> {
    pub fn new(mapper: M) -> Self {
        Self::with(mapper, Live)
    }
}

impl<M: Mapper, const QUEUE: usize, const SOURCES: usize, T> Timed<M, QUEUE, SOURCES, Played<T>> {
    pub fn played(mapper: M, script: T) -> Self {
        Self::with(mapper, Played(script))
    }
}

impl<M: Mapper, const QUEUE: usize, const SOURCES: usize, P> Timed<M, QUEUE, SOURCES, P> {
    fn with(mapper: M, source: P) -> Self {
        const {
            assert!(
                QUEUE > 0 && SOURCES > 0,
                "timed input needs a queue and a source"
            );
        }
        Self {
            queue: Box::default(),
            mapper,
            epoch_us: 0,
            source,
            scratch: Vec::new(),
        }
    }
}

impl<M, const QUEUE: usize, const SOURCES: usize, P> Input<M::Command>
    for Timed<M, QUEUE, SOURCES, P>
where
    M: Mapper,
    M::Command: Clone,
    P: Source<M::Command>,
{
    const LIVE: bool = P::LIVE;
    const RESTS_ON_PAUSE: bool = true;
    fn start(&mut self, at_us: u64) {
        self.queue.reset(at_us);
        self.epoch_us = at_us;
    }
    fn floor_us(&self) -> u64 {
        self.epoch_us
    }
    fn drain(&mut self, cutoff_us: u64, pending: &mut Pending<M::Command>, cap: usize) -> Drained {
        let mut stop = None;
        if !P::LIVE {
            while let Some(sample) = self.queue.pop_through(cutoff_us) {
                let flow = self
                    .mapper
                    .map(sample.change, &mut Commands::new(&mut self.scratch));
                self.scratch.clear();
                if flow == Flow::Stop {
                    stop = stop.or(Some(sample.at_us));
                }
            }
            return Drained { stop, ..IDLE };
        }
        let mut changed = false;
        while let Some(sample) = self.queue.pop_through(cutoff_us) {
            let mut commands = Commands::open(&mut pending.list, pending.sealed);
            let flow = self.mapper.map(sample.change, &mut commands);
            if commands.list.len() > cap && commands.list.len() > commands.before {
                commands.undo();
                let mut dropped = 1;
                while self.queue.pop_through(cutoff_us).is_some() {
                    dropped += 1;
                }
                self.mapper.clear();
                self.epoch_us = self.epoch_us.max(cutoff_us.saturating_add(1));
                return Drained {
                    changed,
                    overflow: Some(dropped),
                    stop,
                };
            }
            if commands.changed {
                pending.owed = true;
                changed = true;
            }
            if flow == Flow::Stop {
                stop = stop.or(Some(sample.at_us));
            }
        }
        Drained {
            changed,
            overflow: None,
            stop,
        }
    }
    fn end_epoch(&mut self, at_us: u64) -> usize {
        let discarded = self.queue.len();
        let origin = at_us.max(self.epoch_us);
        self.queue.reset(origin);
        self.epoch_us = origin;
        self.mapper.clear();
        discarded
    }
    fn script(&self, tick: u64, out: &mut Vec<M::Command>) {
        self.source.script(tick, out);
    }
}
