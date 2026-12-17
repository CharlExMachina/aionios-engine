fn main() {
    #[cfg(target_os = "macos")]
    controller::run();
}

#[cfg(target_os = "macos")]
mod controller {
    use aion_input::apple::Controllers;
    use aion_input::pad::{Event, Source};
    use objc2_foundation::{NSDate, NSRunLoop};
    use std::collections::BTreeSet;
    use std::time::{Duration, Instant};

    const REQUIRE: &str = "AION_INPUT_CONTROLLER_REQUIRE";

    fn required() -> bool {
        match std::env::var_os(REQUIRE).map(|v| v.into_string()) {
            None => false,
            Some(Ok(v)) if v == "0" => false,
            Some(Ok(v)) if v == "1" => true,
            Some(v) => panic!("{REQUIRE}={v:?}: expected 0 or 1"),
        }
    }

    fn spin(seconds: f64) {
        NSRunLoop::mainRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(seconds));
    }

    pub fn run() {
        physical_controller_drains_its_input_queue();
        polling_tracks_connected_controllers_in_stable_slots();
        println!("controller: ok");
    }

    fn physical_controller_drains_its_input_queue() {
        let required = required();
        let mut pads = Controllers::<4>::default();
        let mut queued = None;
        let discovery = Instant::now() + Duration::from_secs(3);
        while queued.is_none() && Instant::now() < discovery {
            spin(0.05);
            pads.poll(|e| {
                if let Event::Connected {
                    slot, queued: true, ..
                } = e
                {
                    queued.get_or_insert(slot);
                }
            });
        }
        let Some(slot) = queued else {
            assert!(
                !required,
                "{REQUIRE}=1 but no controller with an input queue is connected"
            );
            eprintln!(
                "skipped: no controller with an input queue is connected; set {REQUIRE}=1 to require one"
            );
            return;
        };
        eprintln!("move a stick or press a button on controller slot {slot}");
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut seen = false;
        while !seen && Instant::now() < deadline {
            pads.poll(|e| match e {
                Event::Changed { slot: s, .. } | Event::Resync { slot: s, .. } if s == slot => {
                    seen = true
                }
                _ => {}
            });
            spin(0.005);
        }
        assert!(seen || !required, "no queued input state in 10 s");
        if !seen {
            eprintln!("skipped: no input on controller slot {slot} within 10 s");
        }
    }

    fn polling_tracks_connected_controllers_in_stable_slots() {
        let mut pads = Controllers::<4>::default();
        let mut first = Vec::new();
        pads.poll(|e| first.push(e));
        let mut slots = BTreeSet::new();
        for e in &first {
            match e {
                Event::Connected { slot, .. } => {
                    assert!(*slot < 4);
                    assert!(slots.insert(*slot), "slot {slot} connected twice");
                }
                Event::Changed { slot, .. } | Event::Resync { slot, .. } => {
                    assert!(slots.contains(slot), "{e:?} before its connection")
                }
                other => panic!("first poll reported {other:?}"),
            }
        }
        spin(0.05);
        pads.poll(|e| {
            assert!(
                !matches!(e, Event::Connected { .. } | Event::Disconnected { .. }),
                "{e:?}"
            )
        });
    }
}
