//! Native extended gamepads through Apple's Game Controller framework.
//! Drain the hardware queue when available. Some profiles (including Apple's
//! simulated extended controllers) expose only a live extended snapshot.
//! The host decides how to bind the standard button layout to game actions.
/// The portable pad event, re-exported at its original path.
pub use crate::pad::Event;
use crate::pad::{Pad, button::*};
use objc2::{
    available, msg_send,
    rc::{Retained, autoreleasepool},
};
use objc2_game_controller::*;

fn direction(x: f32, y: f32) -> u32 {
    (u32::from(x < -0.5) * LEFT)
        | (u32::from(x > 0.5) * RIGHT)
        | (u32::from(y < -0.5) * DOWN)
        | (u32::from(y > 0.5) * UP)
}

fn extended(p: &GCExtendedGamepad) -> Pad {
    // SAFETY: the framework supplies these mandatory elements for every
    // GCExtendedGamepad. Objects remain retained during each read.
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

/// Input snapshots use Y up, while standard gamepad axes use Y down.
fn queued(input: &GCControllerInputState) -> Option<(Pad, u64)> {
    // SAFETY: all named lookups are guarded and the returned protocols
    // are retained. pressedInput conforms to GCPressedStateInput, whose
    // isPressed selector returns Objective-C BOOL.
    unsafe {
        let pads = input.dpads();
        let keys = input.buttons();
        let stick = pads.objectForKeyedSubscript(GCInputLeftThumbstick?)?;
        let d = pads.objectForKeyedSubscript(GCInputDirectionPad?)?;
        keys.objectForKeyedSubscript(GCInputButtonA?)?;
        let mut buttons = direction(d.xAxis().value(), d.yAxis().value());
        for (key, mask) in [
            (GCInputButtonA, SOUTH),
            (GCInputButtonB, EAST),
            (GCInputButtonX, WEST),
            (GCInputButtonY, NORTH),
            (GCInputLeftShoulder, L1),
            (GCInputRightShoulder, R1),
            (GCInputButtonMenu, START),
        ] {
            if let Some(button) = key.and_then(|k| keys.objectForKeyedSubscript(k)) {
                let pressed: bool = msg_send![&*button.pressedInput(), isPressed];
                if pressed {
                    buttons |= mask
                }
            }
        }
        let age = (input.lastEventLatency() * 1_000_000.).round() as u64;
        Some((
            Pad::new(stick.xAxis().value(), -stick.yAxis().value(), buttons),
            age,
        ))
    }
}

struct Device {
    controller: Retained<GCController>,
    profile: Retained<GCExtendedGamepad>,
    input: Option<Retained<GCControllerLiveInput>>,
    state: Pad,
}
impl Device {
    fn open(controller: Retained<GCController>) -> Option<Self> {
        // SAFETY: GCController.input and the queued-state API are available
        // from macOS 14. The captured extended profile is held until detach.
        unsafe {
            let profile = controller.extendedGamepad()?;
            let input = if available!(macos = 14.0) {
                let live = controller.input();
                live.setInputStateQueueDepth(64);
                if queued(&live.capture()).is_some() {
                    Some(live)
                } else {
                    None
                }
            } else {
                None
            };
            let state = extended(&profile);
            Some(Self {
                controller,
                profile,
                input,
                state,
            })
        }
    }
    fn drain(&mut self, mut f: impl FnMut(Pad, u64, bool)) {
        let old = &mut self.state;
        let mut publish = |state, age, gap: bool| {
            if gap || *old != state {
                *old = state;
                f(state, age, gap);
            }
        };
        if let Some(input) = &self.input {
            // Bound work per poll. Each state is immutable and ordered oldest first.
            for _ in 0..64 {
                // SAFETY: input is live and was created on supported OS versions.
                let Some(s) = (unsafe { input.nextInputState() }) else {
                    break;
                };
                if let Some((value, age)) = queued(&s) {
                    // SAFETY: nextInputState returns a snapshot conforming to
                    // GCDevicePhysicalInputStateDiff. objc2 erases this protocol
                    // qualifier on the typed return. A nil diff indicates a gap.
                    let changed: Option<Retained<objc2::runtime::AnyObject>> =
                        unsafe { msg_send![&*s, changedElements] };
                    publish(value, age, changed.is_none());
                }
            }
        } else {
            publish(extended(&self.profile), 0, false);
        }
    }
}

/// One stable slot per connected controller. Poll on the AppKit thread
/// before stepping simulation, including while paused to drain stale edges.
///
/// On macOS 14 and later each slot drains up to 64 queued input states per
/// poll (the queue depth); older systems and profiles without a queue are
/// sampled once per poll and can miss taps between polls. Slots are drained
/// in slot order, so events are ordered per slot only. See
/// [`crate::pad::Source`].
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

impl<const N: usize> crate::pad::Source for Controllers<N> {
    fn poll(&mut self, emit: impl FnMut(Event)) {
        Controllers::poll(self, emit)
    }
}

impl<const N: usize> Controllers<N> {
    pub fn poll(&mut self, mut emit: impl FnMut(Event)) {
        autoreleasepool(|_| {
            // SAFETY: controllers returns a retained, immutable list. Use
            // object identity only to match an already retained live slot.
            let devices = unsafe { GCController::controllers() };
            let same = |slot: &Device, c: &GCController| std::ptr::eq(&*slot.controller, c);
            for (slot, entry) in self.slots.iter_mut().enumerate() {
                if entry
                    .as_ref()
                    .is_some_and(|p| !devices.iter().any(|c| same(p, &c)))
                {
                    *entry = None;
                    emit(Event::Disconnected { slot });
                }
            }
            for c in devices.iter() {
                if self.slots.iter().flatten().any(|p| same(p, &c)) {
                    continue;
                }
                let Some(slot) = self.slots.iter().position(Option::is_none) else {
                    break;
                };
                if let Some(mut p) = Device::open(c) {
                    p.drain(|_, _, _| {});
                    emit(Event::Connected {
                        slot,
                        state: p.state,
                        queued: p.input.is_some(),
                    });
                    self.slots[slot] = Some(p);
                }
            }
            for (slot, p) in self.slots.iter_mut().enumerate() {
                if let Some(p) = p {
                    p.drain(|state, age_us, gap| {
                        if gap {
                            emit(Event::Resync { slot, state });
                            return;
                        }
                        emit(Event::Changed {
                            slot,
                            state,
                            age_us,
                        })
                    });
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn real_apple_snapshot_round_trips_and_idle_does_not_repeat() {
        autoreleasepool(|_| {
            // SAFETY: only write to a simulated extended controller, never
            // to physical input. No device connection is required.
            unsafe {
                let c = GCController::controllerWithExtendedGamepad();
                let profile = c.extendedGamepad().unwrap();
                let mut d = Device::open(c).unwrap();
                assert_eq!(d.state, Pad::default());
                profile.leftThumbstick().xAxis().setValue(0.625);
                profile.leftThumbstick().yAxis().setValue(-0.5);
                profile.dpad().xAxis().setValue(-1.);
                profile.buttonA().setValue(1.);
                let mut values = Vec::new();
                d.drain(|s, _, _| values.push(s));
                assert_eq!(values.last(), Some(&Pad::new(0.625, 0.5, LEFT | SOUTH)));
                d.drain(|_, _, _| panic!("duplicate"));
                profile.buttonA().setValue(0.);
                d.drain(|s, _, _| values.push(s));
                assert_eq!(values.last().unwrap().buttons, LEFT);
            }
        })
    }
}
