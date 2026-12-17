fn main() {
    #[cfg(target_os = "macos")]
    controller::run();
}

#[cfg(target_os = "macos")]
mod controller {
    use aion_input::apple::Controllers;
    use aion_input::pad::{Event, Source};
    use objc2_foundation::{NSDate, NSRunLoop};
    use std::collections::BTreeMap;
    use std::time::{Duration, Instant};

    const REQUIRE: &str = "AION_INPUT_CONTROLLER_REQUIRE";
    const SLOTS: usize = 4;

    fn required() -> bool {
        match std::env::var_os(REQUIRE).map(|v| v.into_string()) {
            None => false,
            Some(Ok(v)) if v == "0" => false,
            Some(Ok(v)) if v == "1" => true,
            Some(v) => panic!("{REQUIRE}={v:?}: expected 0 or 1"),
        }
    }

    #[derive(Default)]
    struct Inventory {
        connected: BTreeMap<usize, bool>,
    }

    impl Inventory {
        fn record(&mut self, e: &Event) {
            match *e {
                Event::Connected { slot, queued, .. } => {
                    assert!(slot < SLOTS, "{e:?}");
                    assert!(
                        self.connected.insert(slot, queued).is_none(),
                        "slot {slot} connected twice"
                    );
                }
                Event::Disconnected { slot } => {
                    assert!(
                        self.connected.remove(&slot).is_some(),
                        "slot {slot} disconnected while free"
                    );
                }
                Event::Changed { slot, .. } | Event::Resync { slot, .. } => {
                    assert!(self.connected.contains_key(&slot), "{e:?} on a free slot");
                }
            }
        }
    }

    struct Rig {
        pads: Controllers<SLOTS>,
        inventory: Inventory,
    }

    impl Rig {
        fn pump(&mut self, seconds: f64, mut seen: impl FnMut(&Event)) {
            NSRunLoop::mainRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(seconds));
            let inventory = &mut self.inventory;
            self.pads.poll(|e| {
                inventory.record(&e);
                seen(&e);
            });
        }

        fn queued_slot(&self) -> Option<usize> {
            self.inventory
                .connected
                .iter()
                .find_map(|(&slot, &queued)| queued.then_some(slot))
        }
    }

    pub fn run() {
        let required = required();
        let mut rig = Rig {
            pads: Controllers::default(),
            inventory: Inventory::default(),
        };
        let discovery = Instant::now() + Duration::from_secs(if required { 10 } else { 0 });
        rig.pump(0.25, |_| {});
        while rig.queued_slot().is_none() && Instant::now() < discovery {
            rig.pump(0.05, |_| {});
        }
        match rig.queued_slot() {
            Some(slot) if required => a_real_change_arrives_while_connected(&mut rig, slot),
            Some(slot) => eprintln!(
                "skipped: controller slot {slot} is queued but {REQUIRE} is unset, so no input is awaited"
            ),
            None => {
                assert!(
                    !required,
                    "{REQUIRE}=1 but no controller with an input queue is connected"
                );
                eprintln!(
                    "skipped: no controller with an input queue is connected; set {REQUIRE}=1 to require one"
                );
            }
        }
        let known = rig.inventory.connected.clone();
        rig.pump(0.05, |e| {
            assert!(
                !matches!(e, Event::Connected { .. } | Event::Disconnected { .. }),
                "a later poll changed the controller set: {e:?}"
            )
        });
        assert_eq!(rig.inventory.connected, known);
        println!("controller: ok");
    }

    fn a_real_change_arrives_while_connected(rig: &mut Rig, slot: usize) {
        eprintln!("move a stick or press a button on controller slot {slot}");
        let deadline = Instant::now() + Duration::from_secs(30);
        let (mut changed, mut resyncs) = (false, 0);
        while !changed && Instant::now() < deadline {
            rig.pump(0.005, |e| match *e {
                Event::Changed { slot: s, .. } if s == slot => changed = true,
                Event::Resync { slot: s, .. } if s == slot => resyncs += 1,
                Event::Disconnected { slot: s } if s == slot => {
                    panic!("controller slot {slot} disconnected before a change")
                }
                _ => {}
            });
        }
        assert!(changed, "no queued change on slot {slot} in 30 s");
        assert_eq!(rig.inventory.connected.get(&slot), Some(&true));
        eprintln!("slot {slot} changed after {resyncs} resyncs");
    }
}
