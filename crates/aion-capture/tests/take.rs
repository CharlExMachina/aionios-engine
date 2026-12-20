use aion_capture::{
    take::{Action, Appearance, History, Marker, Segment, Take},
    timeline::{Event, Moment, Range, Rate, Schedule},
};
use aion_core::{
    Game,
    replay::{Envelope, Tape, record},
    world::Scene,
};
use anyhow::Result;
use serde::Serialize;

#[derive(Serialize)]
struct Walk<const HZ: u32>;

impl<const HZ: u32> Game for Walk<HZ> {
    const TICK_HZ: u32 = HZ;
    const RULES: &'static str = "walk/1";
    type State = u64;
    type Command = ();
    type Event = ();

    fn step(&self, x: &mut u64, _: &[()], _: &mut Vec<()>) {
        *x += 1;
    }
}

fn run<const HZ: u32>(id: &str, ticks: u64, history: History) -> Result<Segment> {
    let map = Scene::new("example", id, Walk::<HZ>)?;
    let recording = record(map, 0, Tape::new(ticks, vec![])?, 60)?;
    Segment::seal(
        &recording,
        Appearance {
            digest: [7; 32],
            renderer: "metal".into(),
            build: "example".into(),
        },
        history,
    )
}

#[test]
fn same_take_at_fifteen_and_sixty_uses_distinct_verified_states() -> Result<()> {
    let take = Take::new(vec![run::<120>("tail", 480, History::default())?])?;
    let bytes = take.encode()?;
    let take = Take::decode(&bytes)?;
    let scene = Scene::new("example", "tail", Walk::<120>)?;
    let positions = |fps| -> Result<Vec<u64>> {
        let schedule = Schedule::new(&take.source(true), Rate::new(fps, 1)?, Range::default())?;
        let recording = Envelope::open(take.segments()[0].recording())?.decode(&scene)?;
        let mut cursor = recording.seek(&scene, 0)?;
        let mut points = Vec::new();
        while let Some(game) = cursor.advance()? {
            if schedule.tick(points.len() as u64) == Some(game.tick()) {
                points.push(*game.state());
            }
        }
        assert_eq!(cursor.runtime().tick(), 480);
        assert_eq!(points.len() as u64, schedule.frames);
        Ok(points)
    };
    let low = positions(15)?;
    let high = positions(60)?;
    assert_eq!((low.len(), high.len()), (60, 240));
    assert!(high.windows(2).all(|p| p[0] < p[1]));
    assert!(low.iter().eq(high.iter().step_by(4)));
    Ok(())
}

#[test]
fn cuts_different_tick_rates_and_speed_changes_share_an_absolute_clock() -> Result<()> {
    let second = History {
        markers: vec![Marker {
            tick: 31,
            action: Action::Speed {
                rate: Rate::new(1, 2)?,
            },
        }],
        events: vec![Event {
            tick: 31,
            name: "Land".into(),
            data: serde_json::Value::Null,
        }],
        ..History::default()
    };
    let take = Take::new(vec![
        run::<120>("a", 360, History::default())?.cut(241, 361)?,
        run::<60>("b", 60, second)?,
    ])?;
    let take = Take::decode(&take.encode()?)?;
    assert_eq!(take.hz(), 120);
    assert_eq!(take.end(), 301);
    assert_eq!(take.events()[0].tick, 181);
    assert_eq!(take.absolute(0, 240), None);
    for (tick, segment, local) in [
        (1, 0, 241),
        (120, 0, 360),
        (121, 1, 1),
        (180, 1, 30),
        (181, 1, 31),
        (300, 1, 60),
    ] {
        let pos = take.position(Moment {
            tick,
            fraction: 3,
            denominator: 4,
        })?;
        assert_eq!((pos.segment, pos.local.tick), (segment, local));
    }
    let schedule = Schedule::new(&take.source(true), "24000/1001".parse()?, Range::default())?;
    assert_eq!((schedule.frames, schedule.samples), (60, 120000));
    Ok(())
}

#[test]
fn invalid_history_cuts_or_incomplete_data_cannot_be_sealed() -> Result<()> {
    let bad = History {
        events: vec![Event {
            tick: 4,
            name: "Land".into(),
            data: serde_json::Value::Null,
        }],
        ..History::default()
    };
    assert!(run::<120>("tail", 3, bad).is_err());
    assert!(run::<120>("tail", 0, History::default()).is_err());
    let s = run::<120>("tail", 3, History::default())?;
    assert!(s.clone().cut(0, 2).is_err());
    assert!(s.clone().cut(1, 5).is_err());
    let mut bytes = Take::new(vec![s])?.encode()?;
    bytes[19] ^= 1;
    assert!(Take::decode(&bytes).is_err());
    assert!(Take::decode(&bytes[..32]).is_err());
    Ok(())
}

#[test]
fn only_the_matching_draw_accepts_async_display_feedback() -> Result<()> {
    use aion_capture::take::{Delivery, Draw, Journal};
    use aion_present::{PresentTime, TimeDomain, TimingSource};
    let mut journal = Journal::default();
    for id in 11..=13 {
        journal.draw(Draw::submitted(id, id - 10, id * 100), id * 100 + 70);
    }
    let mut sample = PresentTime::new(12, TimeDomain::MachAbsolute, TimingSource::Compositor);
    sample.discarded = true;
    journal.feedback(sample.clone());
    sample.frame = 10;
    journal.feedback(sample.clone());
    sample.frame = 11;
    sample.discarded = false;
    sample.first_pixel_out_ns = Some(500_000);
    journal.feedback(sample.clone());
    sample.frame = 12;
    journal.feedback(sample);
    let take = Take::new(vec![run::<120>("tail", 3, journal.history().clone())?])?;
    let take = Take::decode(&take.encode()?)?;
    let log = take.observation()?;
    assert_eq!(log.discarded, 1);
    assert_eq!(log.unconfirmed, 1);
    assert_eq!(log.points, [(1, 0), (3, 200)]);
    assert_eq!(log.duration_us, 270);
    assert_eq!(
        take.segments()[0].history().draws[0].delivery,
        Delivery::Presented {
            domain: TimeDomain::MachAbsolute,
            time_ns: Some(500_000)
        }
    );
    Ok(())
}
