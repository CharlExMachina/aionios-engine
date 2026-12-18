use crate::pad::{Event, Pad, Source, button::*};
use block2::RcBlock;
use objc2::{
    available, msg_send,
    rc::{Retained, autoreleasepool},
    runtime::{AnyObject, ProtocolObject},
};
use objc2_game_controller::*;
use std::ptr::NonNull;

const QUEUE_DEPTH: usize = 64;

fn direction(x: f32, y: f32) -> u32 {
    (u32::from(x < -0.5) * LEFT)
        | (u32::from(x > 0.5) * RIGHT)
        | (u32::from(y < -0.5) * DOWN)
        | (u32::from(y > 0.5) * UP)
}

fn read_mandatory_extended_elements(p: &GCExtendedGamepad) -> Pad {
    unsafe {
        let d = p.dpad();
        let mut buttons = direction(d.xAxis().value(), d.yAxis().value());
        for (button, mask) in [
            (p.buttonA(), SOUTH),
            (p.buttonB(), EAST),
            (p.buttonX(), WEST),
            (p.buttonY(), NORTH),
            (p.leftShoulder(), L1),
            (p.rightShoulder(), R1),
            (p.buttonMenu(), START),
        ] {
            if button.isPressed() {
                buttons |= mask;
            }
        }
        let stick = p.leftThumbstick();
        Pad::new(stick.xAxis().value(), -stick.yAxis().value(), buttons)
    }
}

struct Names<K> {
    stick: Option<K>,
    dpad: Option<K>,
    south: Option<K>,
    others: [(Option<K>, u32); 6],
}

fn element_names() -> Names<&'static GCInputButtonName> {
    unsafe {
        Names {
            stick: GCInputLeftThumbstick,
            dpad: GCInputDirectionPad,
            south: GCInputButtonA,
            others: [
                (GCInputButtonB, EAST),
                (GCInputButtonX, WEST),
                (GCInputButtonY, NORTH),
                (GCInputLeftShoulder, L1),
                (GCInputRightShoulder, R1),
                (GCInputButtonMenu, START),
            ],
        }
    }
}

fn assemble<K: Copy>(
    names: &Names<K>,
    axes: impl Fn(K) -> Option<(f32, f32)>,
    pressed: impl Fn(K) -> Option<bool>,
) -> Option<Pad> {
    let (x, y) = axes(names.stick?)?;
    let (dx, dy) = axes(names.dpad?)?;
    let south = u32::from(pressed(names.south?)?) * SOUTH;
    let buttons = names
        .others
        .iter()
        .filter(|(key, _)| key.and_then(&pressed) == Some(true))
        .fold(direction(dx, dy) | south, |all, (_, mask)| all | mask);
    Some(Pad::new(x, -y, buttons))
}

fn dpad_axes(input: &GCControllerInputState, key: &GCInputDirectionPadName) -> Option<(f32, f32)> {
    let pad = unsafe { input.dpads().objectForKeyedSubscript(key) }?;
    Some(unsafe { (pad.xAxis().value(), pad.yAxis().value()) })
}

fn button_pressed(input: &GCControllerInputState, key: &GCInputButtonName) -> Option<bool> {
    let button = unsafe { input.buttons().objectForKeyedSubscript(key) }?;
    Some(unsafe { msg_send![&*button.pressedInput(), isPressed] })
}

fn event_age_us(input: &GCControllerInputState) -> u64 {
    let latency = unsafe { input.lastEventLatency() };
    (latency * 1_000_000.).round() as u64
}

fn read_named_elements_if_present(input: &GCControllerInputState) -> Option<(Pad, u64)> {
    let pad = assemble(
        &element_names(),
        |key| dpad_axes(input, key),
        |key| button_pressed(input, key),
    )?;
    Some((pad, event_age_us(input)))
}

fn extended_profile(controller: &GCController) -> Option<Retained<GCExtendedGamepad>> {
    unsafe { controller.extendedGamepad() }
}

fn open_queue_on_macos_14(controller: &GCController) -> Option<Retained<GCControllerLiveInput>> {
    if !available!(macos = 14.0) {
        return None;
    }
    let (live, first) = unsafe {
        let live = controller.input();
        live.setInputStateQueueDepth(QUEUE_DEPTH as isize);
        let first = live.capture();
        (live, first)
    };
    read_named_elements_if_present(&first)?;
    let wake = RcBlock::new(|_: NonNull<ProtocolObject<dyn GCDevicePhysicalInput>>| {});
    unsafe { live.setInputStateAvailableHandler(Some(&wake)) };
    Some(live)
}

fn next_state_of_live_queue(
    queue: &GCControllerLiveInput,
) -> Option<Retained<GCControllerInputState>> {
    unsafe { queue.nextInputState() }
}

fn queued_state_lost_history(state: &GCControllerInputState) -> bool {
    let changed: Option<Retained<AnyObject>> = unsafe { msg_send![state, changedElements] };
    changed.is_none()
}

fn retained_controller_list() -> Vec<Retained<GCController>> {
    unsafe { GCController::controllers() }.to_vec()
}

fn convert(
    slot: usize,
    last: &mut Pad,
    queued: impl IntoIterator<Item = (Option<(Pad, u64)>, bool)>,
    mut emit: impl FnMut(Event),
) {
    for (value, lost_history) in queued {
        let Some((state, age_us)) = value else {
            continue;
        };
        if lost_history {
            *last = state;
            emit(Event::Resync { slot, state });
        } else if *last != state {
            *last = state;
            emit(Event::Changed {
                slot,
                state,
                age_us,
            });
        }
    }
}

struct Device {
    controller: Retained<GCController>,
    profile: Retained<GCExtendedGamepad>,
    queue: Option<Retained<GCControllerLiveInput>>,
    state: Pad,
}

impl Device {
    fn open(controller: Retained<GCController>) -> Option<Self> {
        let profile = extended_profile(&controller)?;
        let queue = open_queue_on_macos_14(&controller);
        let state = read_mandatory_extended_elements(&profile);
        Some(Self {
            controller,
            profile,
            queue,
            state,
        })
    }

    fn drain(&mut self, slot: usize, emit: impl FnMut(Event)) {
        let Some(queue) = &self.queue else {
            let state = read_mandatory_extended_elements(&self.profile);
            convert(slot, &mut self.state, [(Some((state, 0)), false)], emit);
            return;
        };
        let queued = std::iter::from_fn(|| next_state_of_live_queue(queue))
            .take(QUEUE_DEPTH)
            .map(|state| {
                let value = read_named_elements_if_present(&state);
                (value, value.is_some() && queued_state_lost_history(&state))
            });
        convert(slot, &mut self.state, queued, emit);
    }
}

pub struct Controllers<const N: usize> {
    slots: [Option<Device>; N],
}

impl<const N: usize> Default for Controllers<N> {
    fn default() -> Self {
        Self {
            slots: std::array::from_fn(|_| None),
        }
    }
}

fn inventory<C, D>(
    slots: &mut [Option<D>],
    devices: Vec<C>,
    same: impl Fn(&D, &C) -> bool,
    mut open: impl FnMut(usize, C) -> Option<(D, Event)>,
    emit: &mut impl FnMut(Event),
) {
    for (slot, entry) in slots.iter_mut().enumerate() {
        if entry
            .as_ref()
            .is_some_and(|d| !devices.iter().any(|c| same(d, c)))
        {
            *entry = None;
            emit(Event::Disconnected { slot });
        }
    }
    for c in devices {
        if slots.iter().flatten().any(|d| same(d, &c)) {
            continue;
        }
        let Some(slot) = slots.iter().position(Option::is_none) else {
            break;
        };
        if let Some((d, connected)) = open(slot, c) {
            emit(connected);
            slots[slot] = Some(d);
        }
    }
}

impl<const N: usize> Source for Controllers<N> {
    fn poll(&mut self, mut emit: impl FnMut(Event)) {
        autoreleasepool(|_| {
            inventory(
                &mut self.slots,
                retained_controller_list(),
                |d: &Device, c: &Retained<GCController>| std::ptr::eq(&*d.controller, &**c),
                |slot, c| {
                    let mut d = Device::open(c)?;
                    d.drain(slot, |_| {});
                    let connected = Event::Connected {
                        slot,
                        state: d.state,
                        queued: d.queue.is_some(),
                    };
                    Some((d, connected))
                },
                &mut emit,
            );
            for (slot, d) in self.slots.iter_mut().enumerate() {
                if let Some(d) = d {
                    d.drain(slot, &mut emit);
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simulated_extended_gamepad_is_sampled_as_snapshots() {
        autoreleasepool(|_| {
            let c = unsafe { GCController::controllerWithExtendedGamepad() };
            let profile = extended_profile(&c).unwrap();
            let mut d = Device::open(c).unwrap();
            assert!(d.queue.is_none());
            assert_eq!(d.state, Pad::default());
            unsafe {
                profile.leftThumbstick().xAxis().setValue(0.625);
                profile.leftThumbstick().yAxis().setValue(-0.5);
                profile.dpad().xAxis().setValue(-1.);
                profile.buttonA().setValue(1.);
            }
            let mut events = Vec::new();
            d.drain(2, |e| events.push(e));
            assert_eq!(
                events,
                [Event::Changed {
                    slot: 2,
                    state: Pad::new(0.625, 0.5, LEFT | SOUTH),
                    age_us: 0,
                }]
            );
            d.drain(2, |e| panic!("duplicate {e:?}"));
            unsafe { profile.buttonA().setValue(0.) };
            events.clear();
            d.drain(2, |e| events.push(e));
            assert_eq!(
                events,
                [Event::Changed {
                    slot: 2,
                    state: Pad::new(0.625, 0.5, LEFT),
                    age_us: 0,
                }]
            );
        })
    }

    fn named(keys: [Option<&'static str>; 3]) -> Names<&'static str> {
        Names {
            stick: keys[0],
            dpad: keys[1],
            south: keys[2],
            others: [
                (Some("b"), EAST),
                (Some("x"), WEST),
                (Some("y"), NORTH),
                (None, L1),
                (Some("r1"), R1),
                (Some("menu"), START),
            ],
        }
    }

    fn read(names: &Names<&'static str>, present: &[&str]) -> Option<Pad> {
        assemble(
            names,
            |k| match k {
                "stick" if present.contains(&k) => Some((0.5, 0.25)),
                "dpad" if present.contains(&k) => Some((-1., 0.)),
                _ => None,
            },
            |k| {
                present
                    .contains(&k)
                    .then_some(matches!(k, "a" | "b" | "menu"))
            },
        )
    }

    #[test]
    fn named_elements_need_a_stick_a_dpad_and_south_and_skip_absent_buttons() {
        let keys = [Some("stick"), Some("dpad"), Some("a")];
        let all = ["stick", "dpad", "a", "b", "x", "y", "r1", "menu"];
        assert_eq!(
            read(&named(keys), &all),
            Some(Pad::new(0.5, -0.25, LEFT | SOUTH | EAST | START))
        );
        assert_eq!(
            read(&named(keys), &["stick", "dpad", "a"]),
            Some(Pad::new(0.5, -0.25, LEFT | SOUTH))
        );
        for i in 0..3 {
            let mut absent_key = keys;
            absent_key[i] = None;
            assert_eq!(read(&named(absent_key), &all), None, "key {i}");
            let missing: Vec<_> = all
                .iter()
                .copied()
                .filter(|k| Some(*k) != keys[i])
                .collect();
            assert_eq!(read(&named(keys), &missing), None, "element {i}");
        }
    }

    fn take(slots: &mut [Option<u32>], devices: &[u32]) -> Vec<Event> {
        let mut events = Vec::new();
        inventory(
            slots,
            devices.to_vec(),
            |d, c| d == c,
            |slot, c| {
                (c % 2 == 1).then_some((
                    c,
                    Event::Connected {
                        slot,
                        state: Pad::default(),
                        queued: false,
                    },
                ))
            },
            &mut |e| events.push(e),
        );
        events
    }

    #[test]
    fn inventories_keep_each_controller_in_its_slot() {
        let connected = |slot| Event::Connected {
            slot,
            state: Pad::default(),
            queued: false,
        };
        let mut slots = [None; 3];
        assert_eq!(take(&mut slots, &[7, 9]), [connected(0), connected(1)]);
        assert_eq!(take(&mut slots, &[7, 9]), []);
        assert_eq!(take(&mut slots, &[9, 7]), []);
        assert_eq!(slots, [Some(7), Some(9), None]);
        assert_eq!(take(&mut slots, &[9]), [Event::Disconnected { slot: 0 }]);
        assert_eq!(take(&mut slots, &[4, 5, 9]), [connected(0)]);
        assert_eq!(slots, [Some(5), Some(9), None]);
        assert_eq!(take(&mut slots, &[5, 9, 3, 1]), [connected(2)]);
        assert_eq!(slots, [Some(5), Some(9), Some(3)]);
        assert_eq!(
            take(&mut slots, &[1]),
            [
                Event::Disconnected { slot: 0 },
                Event::Disconnected { slot: 1 },
                Event::Disconnected { slot: 2 },
                connected(0),
            ]
        );
        assert_eq!(slots, [Some(1), None, None]);
    }

    #[test]
    fn queued_states_convert_to_changes_and_a_resync_for_lost_history() {
        let south = Pad::new(0., 0., SOUTH);
        let mut last = Pad::default();
        let mut events = Vec::new();
        convert(
            1,
            &mut last,
            [
                (Some((Pad::default(), 5)), false),
                (Some((south, 7)), false),
                (Some((south, 8)), false),
                (None, false),
                (Some((south, 9)), true),
                (Some((Pad::default(), 2)), false),
            ],
            |e| events.push(e),
        );
        assert_eq!(
            events,
            [
                Event::Changed {
                    slot: 1,
                    state: south,
                    age_us: 7,
                },
                Event::Resync {
                    slot: 1,
                    state: south,
                },
                Event::Changed {
                    slot: 1,
                    state: Pad::default(),
                    age_us: 2,
                },
            ]
        );
        assert_eq!(last, Pad::default());
    }
}
