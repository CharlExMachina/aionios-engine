use crate::common::*;
use aion_core::replay::Digest;
use aion_session::{Commands, Config, Flow, Mapper, Pause, Session, Timed};

#[derive(Default)]
struct Pad {
    keys: Keys,
    menu: usize,
}

impl Mapper for Pad {
    type Command = Cmd;
    type Change = Key;
    fn map(&mut self, key: Key, out: &mut Commands<'_, Cmd>) -> Flow {
        if key == Key::Down(9) {
            self.menu += 1;
            return Flow::Stop;
        }
        self.keys.map(key, out)
    }
    fn clear(&mut self) {
        self.keys.clear();
        self.menu = 0;
    }
}

type Host = Session<Lamp<8>, Timed<Pad, 16, 4>, Stage>;
type Outcome = (u64, Digest, Option<Pause>, Vec<(u64, Vec<Cmd>)>);

fn frame(s: &mut Host, now: u64) {
    while s.paused().is_none() {
        let progress = s.advance(now).unwrap();
        let menu = std::mem::take(&mut s.mapper_mut().unwrap().menu);
        if menu > 0 {
            s.pause(Pause::Player, progress.stopped.unwrap()).unwrap();
        }
        if progress.stopped.is_none() {
            return;
        }
    }
}

fn run(frames: &[u64]) -> Outcome {
    let mut s: Host = Session::new(
        scene(),
        World::default(),
        0,
        Config::of::<Lamp<8>>(),
        Timed::new(Pad::default()),
        Stage::default(),
    )
    .unwrap();
    for (at, key) in [
        (10, Key::Down(2)),
        (1_000, Key::Down(9)),
        (5_000, Key::Up(2)),
    ] {
        s.push(0, at, at, key).unwrap();
    }
    for &now in frames {
        frame(&mut s, now);
    }
    (s.tick(), s.digest(), s.paused(), s.batches().to_vec())
}

#[test]
fn a_controller_menu_press_pauses_on_the_same_tick_for_every_frame_schedule() {
    let split = run(&[9_000, 34_000]);
    let single = run(&[34_000]);
    assert_eq!(split.0, 1);
    assert_eq!(split.2, Some(Pause::Player));
    assert_eq!(split.3, [(1, vec![Cmd::Steer(1), Cmd::Steer(0)])]);
    assert_eq!(single, split);
}

#[test]
fn a_stop_commits_the_whole_tick_of_its_sample_and_nothing_after() {
    let mut s: Host = Session::new(
        scene(),
        World::default(),
        0,
        Config::of::<Lamp<8>>(),
        Timed::new(Pad::default()),
        Stage::default(),
    )
    .unwrap();
    for (at, key) in [
        (1_000, Key::Down(9)),
        (2_000, Key::Down(2)),
        (9_000, Key::Up(2)),
    ] {
        s.push(0, at, at, key).unwrap();
    }
    let first = s.advance(30_000).unwrap();
    assert_eq!((first.ticks, first.stopped), (1, Some(1_000)));
    assert_eq!(s.batches(), &[(1, vec![Cmd::Steer(1)])]);
    let rest = s.advance(30_000).unwrap();
    assert_eq!((rest.ticks, rest.stopped), (2, None));
    assert_eq!(s.tick(), 3);
    assert_eq!(s.batches().last(), Some(&(2, vec![Cmd::Steer(0)])));
}

#[test]
fn a_menu_press_during_a_demo_stops_on_the_same_tick_for_every_frame_schedule() {
    let run = |frames: &[u64]| {
        let mut s = demo::<Lamp<8>, _>(
            Pad::default(),
            vec![(1, vec![Cmd::Steer(1)]), (4, vec![Cmd::Steer(0)])],
        );
        s.push(0, 1_000, 1_000, Key::Down(9)).unwrap();
        let mut paused = None;
        for &now in frames {
            while s.paused().is_none() {
                let progress = s.advance(now).unwrap();
                if std::mem::take(&mut s.mapper_mut().unwrap().menu) > 0 {
                    s.pause(Pause::Player, progress.stopped.unwrap()).unwrap();
                    paused = Some(s.tick());
                }
                if progress.stopped.is_none() {
                    break;
                }
            }
        }
        (paused, s.tick(), s.digest(), s.state().x)
    };
    let split = run(&[9_000, 34_000]);
    assert_eq!(split.0, Some(1));
    assert_eq!(run(&[34_000]), split);
}
