//! Physical modifier keys from AppKit `flagsChanged` events.
//!
//! AppKit reports modifier keys only as `flagsChanged` events carrying the
//! changed key's virtual code and the full `modifierFlags` word. The
//! device-independent bits (Shift, Control, Option, Command) say whether
//! *any* key of a group is down; the device-dependent low bits (IOKit
//! `NX_DEVICE*KEYMASK`) say which side. [`Modifiers`] turns that word into
//! one press or release per physical key, so right Shift is reported as
//! [`Key::ShiftRight`] and holding both Shift keys yields all four edges.
//!
//! The legacy host stream merges both Shift keys into one logical modifier
//! reported under code 56; [`Modifiers::legacy_shift`] keeps that behaviour
//! for existing consumers.
//!
//! Pure state machine with no AppKit dependency, so it builds and is tested
//! on every platform.
use aion_present::{Key, WindowEvent};

/// `NSEventModifierFlags` bits read by [`Modifiers`].
pub mod flags {
    /// Any Shift key is down (`NSEventModifierFlagShift`).
    pub const SHIFT: u64 = 1 << 17;
    /// Any Control key is down (`NSEventModifierFlagControl`).
    pub const CONTROL: u64 = 1 << 18;
    /// Any Option key is down (`NSEventModifierFlagOption`).
    pub const OPTION: u64 = 1 << 19;
    /// Any Command key is down (`NSEventModifierFlagCommand`).
    pub const COMMAND: u64 = 1 << 20;
    /// Left Control (`NX_DEVICELCTLKEYMASK`).
    pub const LEFT_CONTROL: u64 = 0x0001;
    /// Left Shift (`NX_DEVICELSHIFTKEYMASK`).
    pub const LEFT_SHIFT: u64 = 0x0002;
    /// Right Shift (`NX_DEVICERSHIFTKEYMASK`).
    pub const RIGHT_SHIFT: u64 = 0x0004;
    /// Left Command (`NX_DEVICELCMDKEYMASK`).
    pub const LEFT_COMMAND: u64 = 0x0008;
    /// Right Command (`NX_DEVICERCMDKEYMASK`).
    pub const RIGHT_COMMAND: u64 = 0x0010;
    /// Left Option (`NX_DEVICELALTKEYMASK`).
    pub const LEFT_OPTION: u64 = 0x0020;
    /// Right Option (`NX_DEVICERALTKEYMASK`).
    pub const RIGHT_OPTION: u64 = 0x0040;
    /// Right Control (`NX_DEVICERCTLKEYMASK`).
    pub const RIGHT_CONTROL: u64 = 0x2000;
}

use flags::*;

/// `(key, AppKit virtual key code, side bit, group bit)`, left then right
/// for each group. Also the order in which edges are emitted.
const SIDES: [(Key, u16, u64, u64); 8] = [
    (Key::ShiftLeft, 0x38, LEFT_SHIFT, SHIFT),
    (Key::ShiftRight, 0x3C, RIGHT_SHIFT, SHIFT),
    (Key::ControlLeft, 0x3B, LEFT_CONTROL, CONTROL),
    (Key::ControlRight, 0x3E, RIGHT_CONTROL, CONTROL),
    (Key::AltLeft, 0x3A, LEFT_OPTION, OPTION),
    (Key::AltRight, 0x3D, RIGHT_OPTION, OPTION),
    (Key::MetaLeft, 0x37, LEFT_COMMAND, COMMAND),
    (Key::MetaRight, 0x36, RIGHT_COMMAND, COMMAND),
];

/// One physical modifier key changed state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edge {
    /// The physical key, for example [`Key::ShiftRight`].
    pub key: Key,
    /// That key's own macOS virtual key code (diagnostics only).
    pub code: u16,
    /// Pressed (`true`) or released.
    pub down: bool,
}

impl Edge {
    /// The portable key event: no text, never a repeat.
    pub fn event(self) -> WindowEvent {
        WindowEvent::Key {
            key: self.key,
            native: u32::from(self.code),
            down: self.down,
            repeat: false,
            text: String::new(),
        }
    }
}

/// Which physical modifier keys are down, as seen through `flagsChanged`,
/// plus the legacy merged Shift state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    /// One bit per entry of `SIDES`.
    down: u8,
    /// Legacy aggregate Shift.
    shift: bool,
}

impl Modifiers {
    /// Apply one `flagsChanged` event: `code` is `NSEvent.keyCode`, `flags`
    /// the raw `modifierFlags` word. Emits one [`Edge`] per physical key
    /// whose state changed, releases before presses, each in the order
    /// left/right Shift, Control, Option, Command.
    ///
    /// The group bit is authoritative: when it is clear, every key of the
    /// group is up. When it is set, the side bits decide. If an event
    /// carries the group bit without any side bit (synthetic or remote
    /// events), the keys already down stay down; if none was, the key
    /// named by `code` (or the left key, for a code outside the group) is
    /// taken as pressed. Caps Lock and Fn are not tracked.
    pub fn flags_changed(&mut self, code: u16, flags: u64, mut emit: impl FnMut(Edge)) {
        let mut next = 0u8;
        for g in 0..SIDES.len() / 2 {
            let (_, _, left, group) = SIDES[2 * g];
            let (_, right_code, right, _) = SIDES[2 * g + 1];
            let held = (self.down >> (2 * g)) & 0b11;
            let bits = if flags & group == 0 {
                0
            } else if flags & (left | right) != 0 {
                u8::from(flags & left != 0) | (u8::from(flags & right != 0) << 1)
            } else if held != 0 {
                held
            } else if code == right_code {
                0b10
            } else {
                0b01
            };
            next |= bits << (2 * g);
        }
        let changed = self.down ^ next;
        for press in [false, true] {
            for (i, &(key, code, ..)) in SIDES.iter().enumerate() {
                let bit = 1u8 << i;
                if changed & bit != 0 && (next & bit != 0) == press {
                    emit(Edge {
                        key,
                        code,
                        down: press,
                    });
                }
            }
        }
        self.down = next;
    }

    /// The legacy merged Shift modifier for the same event: `Some(state)`
    /// when any-Shift changed. Both Shift keys form one logical modifier
    /// whose up edge follows the last lift, independent of side; the host
    /// reports it as key code 56.
    pub fn legacy_shift(&mut self, flags: u64) -> Option<bool> {
        let down = flags & SHIFT != 0;
        (down != self.shift).then(|| {
            self.shift = down;
            down
        })
    }

    /// Forget every key without emitting releases, for focus loss: the
    /// host cancels active actions on `Focus(false)`, and keys still held
    /// on return are reported by their next `flagsChanged`.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// The physical modifier key is down.
    pub fn is_down(&self, key: Key) -> bool {
        SIDES
            .iter()
            .position(|s| s.0 == key)
            .is_some_and(|i| self.down & (1 << i) != 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed(m: &mut Modifiers, code: u16, flags: u64) -> Vec<(Key, bool)> {
        let mut out = Vec::new();
        m.flags_changed(code, flags, |e| out.push((e.key, e.down)));
        out
    }

    #[test]
    fn right_shift_alone_is_right_shift() {
        let mut m = Modifiers::default();
        assert_eq!(
            feed(&mut m, 0x3C, SHIFT | RIGHT_SHIFT),
            [(Key::ShiftRight, true)]
        );
        assert!(m.is_down(Key::ShiftRight) && !m.is_down(Key::ShiftLeft));
        assert_eq!(feed(&mut m, 0x3C, 0), [(Key::ShiftRight, false)]);
        let mut native = Vec::new();
        m.flags_changed(0x3C, SHIFT | RIGHT_SHIFT, |e| native.push(e.event()));
        assert_eq!(
            native,
            [WindowEvent::Key {
                key: Key::ShiftRight,
                native: 0x3C,
                down: true,
                repeat: false,
                text: String::new(),
            }]
        );
    }

    #[test]
    fn overlapping_shift_keeps_all_four_edges() {
        let mut m = Modifiers::default();
        let mut legacy = Vec::new();
        let mut edges = Vec::new();
        for (code, f) in [
            (0x38, SHIFT | LEFT_SHIFT),
            (0x3C, SHIFT | LEFT_SHIFT | RIGHT_SHIFT),
            (0x38, SHIFT | RIGHT_SHIFT),
            (0x3C, 0),
        ] {
            legacy.extend(m.legacy_shift(f));
            edges.extend(feed(&mut m, code, f));
        }
        assert_eq!(
            edges,
            [
                (Key::ShiftLeft, true),
                (Key::ShiftRight, true),
                (Key::ShiftLeft, false),
                (Key::ShiftRight, false),
            ]
        );
        // The legacy stream still merges both keys into one modifier.
        assert_eq!(legacy, [true, false]);
    }

    #[test]
    fn every_other_modifier_reports_its_side() {
        for (key, code, side, group) in SIDES {
            let mut m = Modifiers::default();
            assert_eq!(feed(&mut m, code, group | side), [(key, true)], "{key:?}");
            // Legacy Shift ignores Control, Option and Command entirely.
            assert_eq!(
                m.legacy_shift(group | side),
                (group == SHIFT).then_some(true)
            );
            // Unrelated bits (Caps Lock, Fn, numeric pad) change nothing.
            let noise = (1 << 16) | (1 << 21) | (1 << 23);
            assert_eq!(feed(&mut m, 0x39, group | side | noise), []);
            assert_eq!(feed(&mut m, code, noise), [(key, false)], "{key:?}");
        }
        // Control then Command, released together in one event.
        let mut m = Modifiers::default();
        feed(&mut m, 0x3E, CONTROL | RIGHT_CONTROL);
        feed(
            &mut m,
            0x37,
            CONTROL | RIGHT_CONTROL | COMMAND | LEFT_COMMAND,
        );
        assert_eq!(
            feed(&mut m, 0x37, 0),
            [(Key::ControlRight, false), (Key::MetaLeft, false)]
        );
    }

    #[test]
    fn focus_loss_forgets_held_keys() {
        let mut m = Modifiers::default();
        feed(&mut m, 0x3D, OPTION | RIGHT_OPTION);
        m.legacy_shift(SHIFT | LEFT_SHIFT);
        feed(&mut m, 0x38, SHIFT | LEFT_SHIFT | OPTION | RIGHT_OPTION);
        m.clear();
        assert_eq!(m, Modifiers::default());
        assert!(!m.is_down(Key::AltRight));
        // Released while unfocused: nothing to report on return.
        assert_eq!(feed(&mut m, 0x3D, 0), []);
        assert_eq!(m.legacy_shift(0), None);
        // Still held on return: reported by the next event.
        assert_eq!(
            feed(&mut m, 0x3B, CONTROL | LEFT_CONTROL | SHIFT | LEFT_SHIFT),
            [(Key::ShiftLeft, true), (Key::ControlLeft, true)]
        );
    }

    #[test]
    fn group_bit_without_side_bits_falls_back_to_the_event_key() {
        let mut m = Modifiers::default();
        assert_eq!(feed(&mut m, 0x36, COMMAND), [(Key::MetaRight, true)]);
        // Still held, no side information: unchanged.
        assert_eq!(feed(&mut m, 0x37, COMMAND), []);
        assert_eq!(feed(&mut m, 0x37, 0), [(Key::MetaRight, false)]);
        // A code outside the group counts as the left key.
        assert_eq!(feed(&mut m, 0x00, SHIFT), [(Key::ShiftLeft, true)]);
        // Side bits without the group bit are ignored.
        assert_eq!(feed(&mut m, 0x3C, RIGHT_SHIFT), [(Key::ShiftLeft, false)]);
    }
}
