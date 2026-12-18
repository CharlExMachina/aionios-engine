fn main() {
    #[cfg(target_os = "macos")]
    controller::run();
}

#[cfg(target_os = "macos")]
mod controller {
    use aion_input::apple::Controllers;
    use aion_input::pad::{Event, Source};
    use objc2_foundation::{NSDate, NSRunLoop, NSString};
    use std::collections::BTreeMap;

    const REQUIRE: &str = "AION_INPUT_CONTROLLER_REQUIRE";
    const DEFAULT_MODE: &str = "kCFRunLoopDefaultMode";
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
        fn poll(&mut self, mut seen: impl FnMut(&Event)) {
            let inventory = &mut self.inventory;
            self.pads.poll(|e| {
                inventory.record(&e);
                seen(&e);
            });
        }

        fn next(&mut self, seen: impl FnMut(&Event)) {
            NSRunLoop::mainRunLoop()
                .runMode_beforeDate(&NSString::from_str(DEFAULT_MODE), &NSDate::distantFuture());
            self.poll(seen);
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
        rig.poll(|_| {});
        if required && rig.queued_slot().is_none() {
            eprintln!("connect a controller with an input queue");
            while rig.queued_slot().is_none() {
                rig.next(|_| {});
            }
        }
        match rig.queued_slot() {
            Some(slot) if required => a_real_change_arrives_while_connected(&mut rig, slot),
            _ => eprintln!(
                "skipped: {REQUIRE} is unset, so no controller is awaited; set {REQUIRE}=1 to require one"
            ),
        }
        let known = rig.inventory.connected.clone();
        rig.poll(|e| {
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
        let (mut changed, mut resyncs) = (false, 0);
        while !changed {
            rig.next(|e| match *e {
                Event::Changed { slot: s, .. } if s == slot => changed = true,
                Event::Resync { slot: s, .. } if s == slot => resyncs += 1,
                Event::Disconnected { slot: s } if s == slot => {
                    panic!("controller slot {slot} disconnected before a change")
                }
                _ => {}
            });
        }
        assert_eq!(rig.inventory.connected.get(&slot), Some(&true));
        eprintln!("slot {slot} changed after {resyncs} resyncs");
    }
}
