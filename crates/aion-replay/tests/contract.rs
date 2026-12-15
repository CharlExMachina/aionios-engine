use aion_core::Game;
use aion_replay::{Error, Recording, Tape, record};

struct Counter<const V: u8>;
impl<const V: u8> Game for Counter<V> {
    type Command = i32;
    type Event = i32;
    type State = i64;
    const RULES: &'static str = if V == 1 { "counter/1" } else { "counter/2" };
    const TICK_HZ: u32 = 60;
    fn step(n: &mut i64, commands: &[i32], events: &mut Vec<i32>) {
        *n += 1;
        for cmd in commands {
            *n += i64::from(*cmd);
            if *cmd == 4 {
                events.push(i32::from(V));
            }
        }
    }
}
fn sample() -> Recording<i64, i32> {
    record::<Counter<1>>(
        0,
        Tape::new(600, vec![(22, vec![-1]), (499, vec![4, -4])]).unwrap(),
        60,
    )
    .unwrap()
}
#[test]
fn every_restored_tick_matches_and_exact_seek_does_not_repeat_a_cue() {
    let bytes = sample().encode().unwrap();
    let decoded = Recording::<i64, i32>::decode(&bytes).unwrap();
    let full = decoded.verify::<Counter<1>>().unwrap();
    assert_eq!(full.tick(), 600);
    assert_eq!(*full.state(), 599);
    for from in decoded.checkpoints() {
        let restored = decoded.replay::<Counter<1>>(from, 600).unwrap();
        assert_eq!(restored.state(), full.state());
    }
    let crossing = decoded.replay::<Counter<1>>(498, 499).unwrap();
    assert_eq!(crossing.events(), &[1]);
    assert!(
        decoded
            .replay::<Counter<1>>(540, 540)
            .unwrap()
            .events()
            .is_empty()
    );
}
#[test]
fn events_alone_can_diverge_even_when_all_positions_match() {
    let replay = sample();
    assert!(matches!(
        replay.verify::<Counter<2>>(),
        Err(Error::Incompatible { .. })
    ));
    assert!(matches!(
        replay.compare::<Counter<2>>(),
        Err(Error::Diverged { tick: 499, .. })
    ));
}
#[test]
fn corrupt_truncated_or_unordered_records_are_rejected() {
    let mut bytes = sample().encode().unwrap();
    for len in [0, 7, 32, bytes.len() - 1] {
        assert!(Recording::<i64, i32>::decode(&bytes[..len]).is_err());
    }
    bytes[127] ^= 2;
    assert_eq!(
        Recording::<i64, i32>::decode(&bytes).unwrap_err(),
        Error::BadFile("checksum mismatch")
    );
    assert!(Tape::new(10, vec![(2, vec![1]), (2, vec![2])]).is_err());
    assert!(Tape::new(10, vec![(0, vec![1])]).is_err());
    assert!(Tape::new(10, vec![(11, vec![1])]).is_err());
}
#[test]
fn empty_runs_still_bind_the_initial_state() {
    let a = record::<Counter<1>>(17, Tape::new(0, vec![]).unwrap(), 0).unwrap();
    let b = record::<Counter<1>>(99, Tape::new(0, vec![]).unwrap(), 0).unwrap();
    assert_ne!(a.final_digest(), b.final_digest());
    assert_eq!(*a.verify::<Counter<1>>().unwrap().state(), 17);
}
