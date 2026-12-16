use aion_input::{Axis, Edge::*, Hold, Queue, Rejected, Timeline, pad::Pad};
use core::num::NonZeroU32;
use std::collections::BTreeSet;

const HZ: NonZeroU32 = NonZeroU32::new(120).unwrap();

#[test]
fn epochs_and_fractional_tick_boundaries() {
    let t = Timeline::new(HZ, 1_000_000, 58);
    assert_eq!(t.cutoff(59), 1_008_333);
    assert_eq!(t.through(1_008_333), 58);
    assert_eq!(t.through(1_008_334), 59);
    assert_eq!(t.fraction(1_012_500), 500_000);
    assert_eq!(t.cutoff(58 + 144_000), 1_201_000_000);
    assert_eq!(t.through(1_201_000_000), 144_058);
    assert_eq!(t.through(0), 58);
}

#[test]
fn overflows_never_evict_a_pending_edge() {
    let mut q = Queue::<_, 4, 2>::default();
    for _ in 0..12 {
        q.reset(20);
        assert_eq!(q.push(0, 19, 'z'), Err(Rejected::OldEpoch));
        assert_eq!(q.push(2, 20, 'o'), Err(Rejected::InvalidSource));
        assert_eq!(q.push(1, 22, 'a'), Ok(false));
        assert_eq!(q.push(0, 21, 'b'), Ok(false));
        assert_eq!(q.pop_through(21).unwrap().change, 'b');
        assert_eq!(q.push(1, 21, 'c'), Ok(true));
        assert_eq!(q.push(1, 30, 'd'), Ok(false));
        assert_eq!(q.push(0, 22, 'e'), Ok(false));
        assert_eq!(q.push(0, 90, 'f'), Err(Rejected::Full));
        for expected in "ace".chars() {
            assert_eq!(q.pop_through(22).unwrap().change, expected);
        }
        assert!(q.pop_through(28).is_none());
        assert_eq!(q.push(0, 29, 'g'), Ok(false));
        for expected in "gd".chars() {
            assert_eq!(q.pop_through(30).unwrap().change, expected);
        }
        assert!(q.is_empty());
    }
}

#[test]
fn one_press_per_physical_button_and_one_termination() {
    let mut h = Hold::default();
    assert_eq!(h.update(1, true, false), Some(Press));
    assert_eq!(h.update(1, true, false), None);
    assert_eq!(h.update(4, true, false), Some(Press));
    assert_eq!(h.update(1, false, false), None);
    assert!(h.active());
    assert_eq!(h.update(4, false, true), Some(Cancel));
    assert_eq!(h.update(4, false, false), None);
    assert_eq!(h.update(2, true, false), Some(Press));
    assert_eq!(h.update(2, false, false), Some(Release));
}

#[test]
fn calibration_is_symmetric_with_distinct_start_and_rest_thresholds() {
    let mut raw = Axis::RAW;
    assert_eq!(raw.sample(4100), 0);
    assert!(raw.sample(4600) > 0);
    assert!(raw.sample(4100) > 0);
    assert_eq!(raw.sample(-4100), 0);
    assert!(raw.sample(-4600) < 0);
    assert_eq!(raw.sample(-3604), 0);
    assert_eq!(raw.sample(i16::MIN), -127);
    assert_eq!(raw.sample(i16::MAX), 127);
    for mut a in [Axis::RAW, Axis::FILTERED] {
        let mut mirror = a;
        a.reset();
        let mut prev = 0;
        for i in 0..=32767 {
            let v = a.sample(i);
            assert!(v >= prev);
            assert_eq!(-v, mirror.sample(-i));
            prev = v;
        }
    }
    assert_eq!(Pad::new(-1., 2., 0).x, -32767);
    assert_eq!(Pad::new(-1., 2., 0).y, 32767);
    assert_eq!(Pad::new(f32::NAN, 0., 0), Pad::default());
}

// 60 seconds, three sources, same-timestamp edges and frame stalls. The
// negative control applies every delivered event to the first pending tick.
fn run(schedule: u64, preserve_times: bool) -> Vec<(u64, usize)> {
    let t = Timeline::new(HZ, 0, 0);
    let mut events = Vec::new();
    for i in 0..1000u64 {
        let at = 1 + i * 60000 + (i * 17_539) % 19_991;
        events.push((at, i as usize % 3));
        events.push((at + (i % 17) * 1200, i as usize % 3));
    }
    let mut q = Queue::<_, 64, 3>::default();
    let mut tape = Vec::new();
    let mut next = 0;
    let mut now = 0;
    let mut step = 0;
    let mut frame = 0;
    while now < 60_000_000 {
        let cadence = [30, 50, 60, 90, 120, 144, 165, 240][(schedule % 8) as usize];
        let stride = 1_000_000 / cadence;
        let jitter = ((frame + 17) * 1217 + schedule * 6991) % (1 + stride / 3);
        let interval = match (schedule / 8, frame % 137) {
            (2 | 4, 7) => 40_000,
            (3..=5, 23) => 149_000,
            (0, _) => stride,
            _ => stride + jitter - stride / 6,
        };
        now = (now + interval).min(60_000_000);
        while next < events.len() && events[next].0 <= now {
            let (stamp, source) = events[next];
            q.push(source, if preserve_times { stamp } else { 0 }, next)
                .unwrap();
            next += 1;
        }
        while step < t.through(now) {
            step += 1;
            while let Some(sample) = q.pop_through(t.cutoff(step)) {
                if preserve_times {
                    assert_eq!(step, (events[sample.change].0 * 120).div_ceil(1_000_000));
                }
                tape.push((step, sample.change));
            }
        }
        frame += 1;
    }
    assert_eq!(step, 7200);
    assert_eq!(tape.len(), 2000);
    tape
}

#[test]
fn forty_eight_schedules_make_one_stamped_tape() {
    let stamped: BTreeSet<_> = (0..48).map(|s| run(s, true)).collect();
    let control: BTreeSet<_> = (0..48).map(|s| run(s, false)).collect();
    println!(
        "48 schedules, 2,000 edges each -> {} stamped tapes / {} unstamped",
        stamped.len(),
        control.len()
    );
    assert_eq!(stamped.len(), 1);
    assert!(control.len() > 1);
}
