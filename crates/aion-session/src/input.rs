use aion_input::Queue;

pub trait Mapper {
    type Command;
    type Change;
    fn map(&mut self, change: Self::Change, commands: &mut Commands<'_, Self::Command>);
    fn clear(&mut self);
}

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
}

pub trait Input<C> {
    const RESTS_ON_PAUSE: bool;
    fn start(&mut self, at_us: u64);
    fn floor_us(&self) -> u64;
    fn drain(&mut self, cutoff_us: u64, pending: &mut Pending<C>, cap: usize) -> Drained;
    fn end_epoch(&mut self, at_us: u64) -> usize;
}

pub struct Untimed;

impl<C> Input<C> for Untimed {
    const RESTS_ON_PAUSE: bool = false;
    fn start(&mut self, _: u64) {}
    fn floor_us(&self) -> u64 {
        0
    }
    fn drain(&mut self, _: u64, _: &mut Pending<C>, _: usize) -> Drained {
        Drained {
            changed: false,
            overflow: None,
        }
    }
    fn end_epoch(&mut self, _: u64) -> usize {
        0
    }
}

pub struct Timed<M: Mapper, const QUEUE: usize, const SOURCES: usize> {
    pub(crate) queue: Box<Queue<M::Change, QUEUE, SOURCES>>,
    pub(crate) mapper: M,
    pub(crate) epoch_us: u64,
}

impl<M: Mapper, const QUEUE: usize, const SOURCES: usize> Timed<M, QUEUE, SOURCES> {
    pub fn new(mapper: M) -> Self {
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
        }
    }
}

impl<M, const QUEUE: usize, const SOURCES: usize> Input<M::Command> for Timed<M, QUEUE, SOURCES>
where
    M: Mapper,
    M::Command: Clone,
{
    const RESTS_ON_PAUSE: bool = true;
    fn start(&mut self, at_us: u64) {
        self.queue.reset(at_us);
        self.epoch_us = at_us;
    }
    fn floor_us(&self) -> u64 {
        self.epoch_us
    }
    fn drain(&mut self, cutoff_us: u64, pending: &mut Pending<M::Command>, cap: usize) -> Drained {
        let mut changed = false;
        while let Some(sample) = self.queue.pop_through(cutoff_us) {
            let mut commands = Commands::open(&mut pending.list, pending.sealed);
            self.mapper.map(sample.change, &mut commands);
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
                };
            }
            if commands.changed {
                pending.owed = true;
                changed = true;
            }
        }
        Drained {
            changed,
            overflow: None,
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
}
