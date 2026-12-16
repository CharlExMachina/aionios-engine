use crate::common::*;
use aion_session::{Config, Pause, Progress, Refused, Session, Timed};
use core::num::NonZeroU32;

type Focus = (Result<Progress, Refused>, Vec<(u64, Vec<Cmd>)>, World);

fn focus(at: u64, sample: u64) -> Focus {
    let mut s = live::<Lamp<4096>, 16>(World::default(), 0);
    s.push(1, sample, sample, Key::Down(1)).unwrap();
    let r = s.interrupt(at, at);
    assert_eq!(s.paused(), Some(Pause::Focus));
    (r, s.batches().to_vec(), s.state().clone())
}

#[test]
fn focus_loss_on_an_exact_boundary_commits_no_extra_tick() {
    let (r, batches, w) = focus(25_000, 20_000);
    assert_eq!(r.unwrap().ticks, 3);
    assert_eq!(batches, [(3, vec![Cmd::Steer(-1), Cmd::Steer(0)])]);
    assert_eq!(w.x, 0);
}

#[test]
fn focus_loss_on_either_side_of_a_boundary() {
    let (before, batches, _) = focus(24_999, 20_000);
    assert_eq!(before.unwrap().ticks, 3);
    assert_eq!(batches, [(3, vec![Cmd::Steer(-1), Cmd::Steer(0)])]);
    let (after, batches, w) = focus(25_001, 20_000);
    assert_eq!(after.unwrap().ticks, 4);
    assert_eq!(
        batches,
        [(3, vec![Cmd::Steer(-1)]), (4, vec![Cmd::Steer(0)])]
    );
    assert_eq!(w.x, -1);
}

#[test]
fn focus_loss_takes_samples_stamped_at_its_instant_and_none_after() {
    let (r, batches, _) = focus(25_000, 25_000);
    assert_eq!(r.unwrap().ticks, 3);
    assert_eq!(batches, [(3, vec![Cmd::Steer(-1), Cmd::Steer(0)])]);
    let (r, batches, _) = focus(20_000, 20_001);
    assert_eq!(r.unwrap().ticks, 3);
    assert!(batches.is_empty());
}

#[test]
fn focus_loss_at_zero_and_after_a_sealed_boundary_uses_the_next_open_tick() {
    let (r, batches, _) = focus(0, 0);
    assert_eq!(r.unwrap().ticks, 1);
    assert_eq!(batches, [(1, vec![Cmd::Steer(-1), Cmd::Steer(0)])]);

    let mut s = live::<Lamp<4096>, 16>(World::default(), 0);
    s.push(1, 20_000, 20_000, Key::Down(1)).unwrap();
    assert_eq!(s.advance(25_000).unwrap().ticks, 3);
    assert_eq!(s.interrupt(25_000, 25_000).unwrap().ticks, 1);
    assert_eq!(s.batches()[1], (4, vec![Cmd::Steer(0)]));
    assert_eq!(s.state().x, -1);
}

#[test]
fn a_retired_focus_callback_is_refused_after_resume_and_after_overflow() {
    let mut s = live::<Lamp<4096>, 16>(World::default(), 0);
    s.pause(Pause::Player, 100).unwrap();
    assert!(s.unpause(200));
    assert_eq!(s.interrupt(150, 201), Err(Refused::OldEpoch));
    assert_eq!(s.paused(), None);
    s.push(0, 200, 200, Key::Down(0)).unwrap();
    assert_eq!(
        s.interrupt(200, 300).unwrap().ticks,
        1,
        "a tie joins the new epoch"
    );

    let mut t = live::<Lamp<1>, 16>(World::default(), 0);
    t.push(0, 10, 10, Key::Down(0)).unwrap();
    t.push(0, 20, 20, Key::Up(0)).unwrap();
    assert_eq!(t.advance(9_000).unwrap().dropped, 1);
    assert_eq!(t.interrupt(8_000, 9_000), Err(Refused::OldEpoch));
    assert_eq!(t.tick(), 1);
}

#[test]
fn a_delayed_focus_loss_takes_nothing_stamped_after_it() {
    let mut s = live::<Lamp<4096>, 16>(World::default(), 0);
    s.advance(6_000).unwrap();
    s.push(1, 5_000, 6_000, Key::Down(1)).unwrap();
    assert_eq!(s.interrupt(4_000, 6_001).unwrap().ticks, 1);
    assert!(s.batches().is_empty());
    assert_eq!(s.counters().discarded, 1);
}

#[test]
fn focus_loss_after_a_stall_only_pauses() {
    let mut s = live::<Lamp<4096>, 16>(World::default(), 0);
    s.push(1, 10, 10, Key::Down(1)).unwrap();
    assert_eq!(s.interrupt(500_000, 500_000).unwrap(), Progress::default());
    assert_eq!(s.paused(), Some(Pause::Focus));
    assert_eq!(s.tick(), 0);
    assert_eq!(s.counters().discarded, 1);
}

#[test]
fn a_stall_pauses_instead_of_catching_up_and_step_ignores_it() {
    let mut s = live::<Lamp<4096>, 16>(World::default(), 0);
    assert_eq!(s.advance(100_000).unwrap().ticks, 12);
    assert_eq!(s.advance(400_000).unwrap(), Progress::default());
    assert_eq!(s.paused(), Some(Pause::Stall));
    assert_eq!((s.tick(), s.counters().stalls), (12, 1));
    s.step().unwrap();
    assert_eq!(s.tick(), 13);
    assert!(s.unpause(400_000));
    assert_eq!(s.advance(400_000 + TICK_US + 1).unwrap().ticks, 1);
}

#[test]
fn a_long_gap_limit_catches_up_a_hitch_and_pauses_past_it() {
    let config = Config {
        max_gap_us: 1_000_000,
        ..Config::of::<Lamp<4096>>()
    };
    let mut s: Edit<Lamp<4096>> = Session::new(
        World::default(),
        0,
        config,
        aion_session::Untimed,
        Stage::default(),
    )
    .unwrap();
    assert_eq!(s.advance(200_000).unwrap().ticks, 24);
    assert_eq!(s.advance(1_200_001).unwrap(), Progress::default());
    assert_eq!(s.paused(), Some(Pause::Stall));
}

#[test]
fn the_clock_starts_at_the_first_frame_and_samples_are_conditioned() {
    let mut s = live::<Lamp<4096>, 16>(World::default(), 0);
    s.push(0, 50, 50, Key::Down(0)).unwrap();
    assert!(s.start_clock(1_000_000));
    assert_eq!(s.advance(1_000_000 + TICK_US + 1).unwrap().ticks, 1);
    assert!(s.state().held);
    assert!(!s.start_clock(2_000_000));

    s.push(1, 1_020_000, 1_010_000, Key::Down(1)).unwrap();
    s.push(1, 1_005_000, 1_011_000, Key::Up(1)).unwrap();
    assert_eq!(s.counters().clamps, 2);
    s.push(2, 1_000_100, 1_011_000, Key::Down(2)).unwrap();
    assert_eq!(s.counters().late, 2);
    assert_eq!(s.advance(1_000_000 + 2 * TICK_US + 1).unwrap().ticks, 1);
    assert_eq!(
        s.batches()[1].1,
        [Cmd::Steer(1), Cmd::Steer(-1), Cmd::Steer(1)]
    );
}

#[test]
fn a_rate_change_keeps_the_fraction_of_the_current_tick() {
    let mut s = live::<Lamp<4096>, 16>(World::default(), 0);
    let half = TICK_US / 2;
    for f in 1..=100 {
        s.advance(f * 10_000).unwrap();
    }
    assert_eq!(s.advance(1_000_000 + half).unwrap().ticks, 0);
    assert_eq!(s.tick(), 120);
    let alpha = s.alpha();
    assert!((499_000..501_000).contains(&alpha), "{alpha}");
    let slow = NonZeroU32::new(60).unwrap();
    assert_eq!(s.set_rate(slow, 1_000_000 + half).unwrap().ticks, 0);
    assert!(s.alpha().abs_diff(alpha) < 1_000, "{}", s.alpha());
    let next = 1_000_000 + half + 8_335;
    assert_eq!(s.advance(next - 1).unwrap().ticks, 0);
    assert_eq!(s.advance(next).unwrap().ticks, 1);
    assert_eq!(s.advance(next + 16_667).unwrap().ticks, 1);
}

#[test]
fn a_rate_change_while_paused_applies_from_the_unpause() {
    let mut s = live::<Lamp<4096>, 16>(World::default(), 0);
    s.pause(Pause::Player, 0).unwrap();
    let quarter = NonZeroU32::new(30).unwrap();
    assert_eq!(s.set_rate(quarter, 10).unwrap(), Progress::default());
    assert!(s.unpause(100));
    assert_eq!(s.advance(100 + 33_333).unwrap().ticks, 0);
    assert_eq!(s.advance(100 + 33_334).unwrap().ticks, 1);
}

#[test]
fn slow_motion_commits_the_same_ticks() {
    let run = |rate: u32| {
        let config = Config {
            rate: NonZeroU32::new(rate).unwrap(),
            ..Config::of::<Lamp<4096>>()
        };
        let mut s: Live<Lamp<4096>> = Session::new(
            World::default(),
            0,
            config,
            Timed::new(Keys::default()),
            Stage::default(),
        )
        .unwrap();
        let period = 1_000_000 / u64::from(rate);
        s.push(1, period / 2, period / 2, Key::Down(1)).unwrap();
        s.push(1, 5 * period + 1, 5 * period + 1, Key::Up(1))
            .unwrap();
        for f in 1..=10 {
            s.advance(f * period).unwrap();
        }
        (s.tick(), s.digest())
    };
    assert_eq!(run(120), run(60));
}

#[test]
fn every_committed_tick_says_whether_it_is_the_last_of_its_call() {
    let mut s = edit::<Lamp<4096>>(0);
    s.submit(Cmd::Steer(1)).unwrap();
    assert_eq!(s.advance(3 * TICK_US + 3).unwrap().ticks, 3);
    s.step().unwrap();
    assert_eq!(
        s.hooks().seen,
        [
            (1, 1, 1, false),
            (2, 2, 1, false),
            (3, 3, 1, true),
            (4, 4, 1, true)
        ]
    );
    assert_eq!(s.events().len(), 1);
    assert_eq!(s.events()[0], (4, Ev::Moved(4)));
}
