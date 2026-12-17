use aion_present::{Key, WindowEvent};

pub mod flags {
    pub const SHIFT: u64 = 1 << 17;
    pub const CONTROL: u64 = 1 << 18;
    pub const OPTION: u64 = 1 << 19;
    pub const COMMAND: u64 = 1 << 20;
    pub const LEFT_CONTROL: u64 = 0x0001;
    pub const LEFT_SHIFT: u64 = 0x0002;
    pub const RIGHT_SHIFT: u64 = 0x0004;
    pub const LEFT_COMMAND: u64 = 0x0008;
    pub const RIGHT_COMMAND: u64 = 0x0010;
    pub const LEFT_OPTION: u64 = 0x0020;
    pub const RIGHT_OPTION: u64 = 0x0040;
    pub const RIGHT_CONTROL: u64 = 0x2000;
}

use flags::*;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edge {
    pub key: Key,
    pub code: u16,
    pub down: bool,
}

impl Edge {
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    down: u8,
}

impl Modifiers {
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

    pub fn clear(&mut self) {
        *self = Self::default();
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
        let mut edges = Vec::new();
        for (code, f) in [
            (0x38, SHIFT | LEFT_SHIFT),
            (0x3C, SHIFT | LEFT_SHIFT | RIGHT_SHIFT),
            (0x38, SHIFT | RIGHT_SHIFT),
            (0x3C, 0),
        ] {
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
    }

    #[test]
    fn every_other_modifier_reports_its_side() {
        for (key, code, side, group) in SIDES {
            let mut m = Modifiers::default();
            assert_eq!(feed(&mut m, code, group | side), [(key, true)], "{key:?}");
            let noise = (1 << 16) | (1 << 21) | (1 << 23);
            assert_eq!(feed(&mut m, 0x39, group | side | noise), []);
            assert_eq!(feed(&mut m, code, noise), [(key, false)], "{key:?}");
        }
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
        feed(&mut m, 0x38, SHIFT | LEFT_SHIFT | OPTION | RIGHT_OPTION);
        m.clear();
        assert_eq!(m, Modifiers::default());
        assert_eq!(feed(&mut m, 0x3D, 0), []);
        assert_eq!(
            feed(&mut m, 0x3B, CONTROL | LEFT_CONTROL | SHIFT | LEFT_SHIFT),
            [(Key::ShiftLeft, true), (Key::ControlLeft, true)]
        );
    }

    #[test]
    fn group_bit_without_side_bits_falls_back_to_the_event_key() {
        let mut m = Modifiers::default();
        assert_eq!(feed(&mut m, 0x36, COMMAND), [(Key::MetaRight, true)]);
        assert_eq!(feed(&mut m, 0x37, COMMAND), []);
        assert_eq!(feed(&mut m, 0x37, 0), [(Key::MetaRight, false)]);
        assert_eq!(feed(&mut m, 0x00, SHIFT), [(Key::ShiftLeft, true)]);
        assert_eq!(feed(&mut m, 0x3C, RIGHT_SHIFT), [(Key::ShiftLeft, false)]);
    }
}
