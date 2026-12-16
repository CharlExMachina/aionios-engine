//! A small generic test game: one holdable button and a steering axis.
//! `Lamp<P>` accepts `P` commands per tick.
#![allow(dead_code)]

use aion_core::Game;
use aion_input::{Edge, Hold};
use aion_session::{Config, Controls, Mapper, Session};
use serde::{Deserialize, Serialize};

pub const HZ: u32 = 120;
/// Microseconds per tick at 120 Hz, rounded down.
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

pub struct Lamp<const P: usize, const REST: bool = true>;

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
        Cmd::Cancel if w.held => {
            w.held = false;
            w.cancels += 1;
            events.push(Ev::Cancelled);
        }
        Cmd::Steer(a) => w.axis = a.clamp(-1, 1),
        Cmd::Mark(n) => w.marks += i64::from(n),
        _ => {}
    }
}

impl<const P: usize, const REST: bool> Game for Lamp<P, REST> {
    const TICK_HZ: u32 = HZ;
    const RULES: &'static str = "lamp/1";
    type State = World;
    type Command = Cmd;
    type Event = Ev;
    fn step(w: &mut World, commands: &[Cmd], events: &mut Vec<Ev>) {
        for c in commands {
            apply(w, c, events);
        }
        if w.axis != 0 {
            w.x += i64::from(w.axis);
            events.push(Ev::Moved(w.x));
        }
    }
}

impl<const P: usize, const REST: bool> Controls for Lamp<P, REST> {
    const PENDING: usize = P;
    type Mapper = Keys;
    fn rest(w: &World, out: &mut Vec<Cmd>) {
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

/// Key 0 and key 3 both hold the button; keys 1 and 2 steer left and right
/// (the most recent one wins).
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
impl Mapper<Cmd> for Keys {
    type Change = Key;
    fn map(&mut self, change: Key, out: &mut Vec<Cmd>) {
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
    }
    fn clear(&mut self) {
        *self = Self::default();
    }
}

pub type Small = Lamp<8>;
pub type Roomy = Lamp<4096>;

pub fn session<const P: usize>(now: u64) -> Session<Lamp<P>, 16, 4> {
    Session::new(World::default(), now, Config::of::<Lamp<P>>()).unwrap()
}

pub fn session_with<const P: usize, const REST: bool>(now: u64) -> Session<Lamp<P, REST>, 16, 4> {
    Session::new(World::default(), now, Config::of::<Lamp<P, REST>>()).unwrap()
}

/// A deterministic pseudo-random stream.
pub struct Rng(pub u64);
impl Rng {
    pub fn below(&mut self, n: u64) -> u64 {
        aion_core::random_word(&mut self.0) % n
    }
}
