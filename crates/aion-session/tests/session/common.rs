use aion_core::Game;
use aion_core::replay::Tape;
use aion_input::{Edge, Hold};
use aion_session::{
    Commands, Config, Controls, Flow, Hooks, Mapper, Played, Session, Timed, Untimed,
};
use serde::{Deserialize, Serialize};

pub const HZ: u32 = 120;
pub const TICK_US: u64 = 1_000_000 / HZ as u64;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct World {
    pub held: bool,
    pub axis: i8,
    pub x: i64,
    pub presses: u32,
    pub releases: u32,
    pub cancels: u32,
    pub marks: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cmd {
    Press,
    Release,
    Cancel,
    Clear,
    Steer(i8),
    Mark(i32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ev {
    Pressed,
    Released,
    Cancelled,
    Moved(i64),
}

fn apply(w: &mut World, c: &Cmd, events: &mut Vec<Ev>) {
    match *c {
        Cmd::Press if !w.held => {
            w.held = true;
            w.presses += 1;
            events.push(Ev::Pressed);
        }
        Cmd::Release if w.held => {
            w.held = false;
            w.releases += 1;
            events.push(Ev::Released);
        }
        Cmd::Cancel | Cmd::Clear if w.held => {
            w.held = false;
            w.cancels += 1;
            events.push(Ev::Cancelled);
        }
        Cmd::Steer(a) => w.axis = a.clamp(-1, 1),
        Cmd::Mark(n) => w.marks += i64::from(n),
        _ => {}
    }
    if *c == Cmd::Clear {
        w.axis = 0;
    }
}

fn step(w: &mut World, commands: &[Cmd], events: &mut Vec<Ev>) {
    for c in commands {
        apply(w, c, events);
    }
    if w.axis != 0 {
        w.x += i64::from(w.axis);
        events.push(Ev::Moved(w.x));
    }
}

#[derive(Default, Serialize)]
pub struct Lamp<const P: usize, const REST: bool = true>;

impl<const P: usize, const REST: bool> Game for Lamp<P, REST> {
    const TICK_HZ: u32 = HZ;
    const RULES: &'static str = "lamp/1";
    type State = World;
    type Command = Cmd;
    type Event = Ev;
    fn step(&self, w: &mut World, commands: &[Cmd], events: &mut Vec<Ev>) {
        step(w, commands, events)
    }
}

impl<const P: usize, const REST: bool> Controls for Lamp<P, REST> {
    const PENDING: usize = P;
    fn rest(w: &World, _: &[Cmd], out: &mut Vec<Cmd>) {
        if !REST {
            return;
        }
        if w.held {
            out.push(Cmd::Cancel);
        }
        if w.axis != 0 {
            out.push(Cmd::Steer(0));
        }
    }
    fn preview(w: &mut World, c: &Cmd, events: &mut Vec<Ev>) {
        apply(w, c, events);
    }
}

#[derive(Default, Serialize)]
pub struct Plain<const P: usize>;

impl<const P: usize> Game for Plain<P> {
    const TICK_HZ: u32 = HZ;
    const RULES: &'static str = "plain/1";
    type State = World;
    type Command = Cmd;
    type Event = Ev;
    fn step(&self, w: &mut World, commands: &[Cmd], events: &mut Vec<Ev>) {
        step(w, commands, events)
    }
}

impl<const P: usize> Controls for Plain<P> {
    const PENDING: usize = P;
    fn rest(w: &World, live: &[Cmd], out: &mut Vec<Cmd>) {
        if !live.is_empty() || w.held || w.axis != 0 {
            out.push(Cmd::Clear);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Down(u8),
    Up(u8),
}

#[derive(Default)]
pub struct Keys {
    hold: Hold,
    left: bool,
    right: bool,
    last: i8,
    axis: i8,
}

impl Mapper for Keys {
    type Command = Cmd;
    type Change = Key;
    fn map(&mut self, change: Key, out: &mut Commands<'_, Cmd>) -> Flow {
        let (key, down) = match change {
            Key::Down(k) => (k, true),
            Key::Up(k) => (k, false),
        };
        match key {
            0 | 3 => {
                if let Some(edge) = self.hold.update(1 << key, down, false) {
                    out.push(match edge {
                        Edge::Press => Cmd::Press,
                        Edge::Release => Cmd::Release,
                        Edge::Cancel => Cmd::Cancel,
                    });
                }
            }
            1 | 2 => {
                if key == 1 {
                    self.left = down;
                } else {
                    self.right = down;
                }
                if down {
                    self.last = if key == 1 { -1 } else { 1 };
                }
                let axis = match (self.left, self.right) {
                    (true, true) => self.last,
                    (true, false) => -1,
                    (false, true) => 1,
                    (false, false) => 0,
                };
                if axis != self.axis {
                    self.axis = axis;
                    out.push(Cmd::Steer(axis));
                }
            }
            _ => {}
        }
        Flow::Continue
    }
    fn clear(&mut self) {
        *self = Self::default();
    }
}

#[derive(Default)]
pub struct Stage {
    pub seen: Vec<(u64, i64, usize, bool)>,
}

impl<G: Game<State = World, Command = Cmd, Event = Ev>> Hooks<G> for Stage {
    fn committed(&mut self, tick: u64, state: &World, events: &[Ev], last: bool) {
        self.seen.push((tick, state.x, events.len(), last));
    }
}

pub type Live<G, const QUEUE: usize = 16> = Session<G, Timed<Keys, QUEUE, 4>, Stage>;
pub type Edit<G> = Session<G, Untimed, Stage>;
pub type Replay<G> = Session<G, Played<Tape<Cmd>>, Stage>;
pub type Demo<G, M = Keys> = Session<G, Timed<M, 16, 4, Played<Tape<Cmd>>>, Stage>;

pub fn scene<G: Game + Default + Serialize>() -> aion_core::world::Scene<G> {
    aion_core::world::Scene::new("sessions", "sandbox", G::default()).unwrap()
}

pub fn live<
    G: Default + Serialize + Controls<State = World, Command = Cmd, Event = Ev>,
    const QUEUE: usize,
>(
    initial: World,
    now: u64,
) -> Live<G, QUEUE> {
    Session::new(
        scene(),
        initial,
        now,
        Config::of::<G>(),
        Timed::new(Keys::default()),
        Stage::default(),
    )
    .unwrap()
}

pub fn edit<G: Default + Serialize + Controls<State = World, Command = Cmd, Event = Ev>>(
    now: u64,
) -> Edit<G> {
    Session::new(
        scene(),
        World::default(),
        now,
        Config::of::<G>(),
        Untimed,
        Stage::default(),
    )
    .unwrap()
}

pub fn tape(batches: Vec<(u64, Vec<Cmd>)>) -> Tape<Cmd> {
    let ticks = batches.last().map_or(0, |b| b.0);
    Tape::new(ticks, batches).unwrap()
}

pub fn replay<G: Default + Serialize + Controls<State = World, Command = Cmd, Event = Ev>>(
    batches: Vec<(u64, Vec<Cmd>)>,
) -> Replay<G> {
    Session::new(
        scene(),
        World::default(),
        0,
        Config::of::<G>(),
        Played(tape(batches)),
        Stage::default(),
    )
    .unwrap()
}

pub fn demo<
    G: Default + Serialize + Controls<State = World, Command = Cmd, Event = Ev>,
    M: Mapper<Command = Cmd, Change = Key>,
>(
    mapper: M,
    batches: Vec<(u64, Vec<Cmd>)>,
) -> Demo<G, M> {
    Session::new(
        scene(),
        World::default(),
        0,
        Config::of::<G>(),
        Timed::played(mapper, tape(batches)),
        Stage::default(),
    )
    .unwrap()
}

pub struct Rng(pub u64);

impl Rng {
    pub fn below(&mut self, n: u64) -> u64 {
        aion_core::random_word(&mut self.0) % n
    }
}
