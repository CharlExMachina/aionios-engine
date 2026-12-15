use aion_core::{Game, Stamp, run_batch, seal};
use aion_replay::{Recording, Tape, hex, record};

struct Counter;
impl Game for Counter {
    type State = i64;
    type Command = i32;
    type Event = i64;
    const TICK_HZ: u32 = 60;
    const RULES: &'static str = "counter-v1";

    fn step(state: &mut i64, input: &[i32], events: &mut Vec<i64>) {
        for command in input {
            *state = state
                .checked_add(i64::from(*command))
                .expect("counter overflow");
            events.push(*state);
        }
    }
}
fn main() -> Result<(), aion_replay::Error> {
    let edges = vec![
        (
            Stamp {
                tick: 19,
                source: 1,
                sequence: 0,
            },
            -1,
        ),
        (
            Stamp {
                tick: 8,
                source: 1,
                sequence: 0,
            },
            7,
        ),
    ];
    let tape = Tape::new(120, seal(120, edges).unwrap())?;
    let bytes = record::<Counter>(3, tape, 15)?.encode()?;
    let saved = Recording::<i64, i32>::decode(&bytes)?;
    let results = run_batch(8, 2, |_| saved.verify::<Counter>().map(|r| r.into_state()));
    for world in results {
        assert_eq!(world.expect("worker panic")?, 9);
    }
    let after = saved.replay::<Counter>(18, 19)?;
    assert_eq!(after.events(), &[9]);
    println!(
        "8 worlds matched. Final digest {}",
        hex(saved.final_digest())
    );
    Ok(())
}
