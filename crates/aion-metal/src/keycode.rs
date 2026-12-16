//! macOS virtual key codes (`kVK_*` in Carbon's `Events.h`, as delivered by
//! `NSEvent.keyCode`) mapped to portable physical keys.
//!
//! The codes name physical positions on an ANSI/ISO/JIS Apple keyboard, so
//! the mapping does not depend on the active layout. It follows the same
//! correspondence browsers use to produce `KeyboardEvent.code` on macOS
//! (W3C UI Events code values), so a binding table keyed by
//! [`aion_present::Key`] behaves identically in the native and web players.
//!
//! [`TABLE`] and [`key`] use ANSI positions. On ISO keyboards AppKit reports
//! the key left of `1` as 0x0A and the extra key next to left Shift as
//! 0x32, the reverse of the table; [`key_on`] normalises that when the
//! hardware layout is known. The AppKit host cannot query the layout yet
//! (it needs the Carbon `KBGetLayoutType(LMGetKbdType())` call, which has
//! no reviewed binding), so its events use the ANSI table and ISO users
//! see `Backquote` and `IntlBackslash` swapped. Hosts that know the layout
//! (a user setting, for example) can map with [`key_on`]; the native code
//! is always kept for diagnostics.
//!
//! Pure data with no AppKit dependency, so it builds and is tested on every
//! platform.
use aion_present::Key;

/// `(macOS virtual key code, portable key)`. Every code appears once and
/// every key at most once.
pub const TABLE: &[(u16, Key)] = &[
    (0x00, Key::KeyA),
    (0x01, Key::KeyS),
    (0x02, Key::KeyD),
    (0x03, Key::KeyF),
    (0x04, Key::KeyH),
    (0x05, Key::KeyG),
    (0x06, Key::KeyZ),
    (0x07, Key::KeyX),
    (0x08, Key::KeyC),
    (0x09, Key::KeyV),
    // kVK_ISO_Section: the extra ISO key next to left Shift.
    (0x0A, Key::IntlBackslash),
    (0x0B, Key::KeyB),
    (0x0C, Key::KeyQ),
    (0x0D, Key::KeyW),
    (0x0E, Key::KeyE),
    (0x0F, Key::KeyR),
    (0x10, Key::KeyY),
    (0x11, Key::KeyT),
    (0x12, Key::Digit1),
    (0x13, Key::Digit2),
    (0x14, Key::Digit3),
    (0x15, Key::Digit4),
    (0x16, Key::Digit6),
    (0x17, Key::Digit5),
    (0x18, Key::Equal),
    (0x19, Key::Digit9),
    (0x1A, Key::Digit7),
    (0x1B, Key::Minus),
    (0x1C, Key::Digit8),
    (0x1D, Key::Digit0),
    (0x1E, Key::BracketRight),
    (0x1F, Key::KeyO),
    (0x20, Key::KeyU),
    (0x21, Key::BracketLeft),
    (0x22, Key::KeyI),
    (0x23, Key::KeyP),
    (0x24, Key::Enter),
    (0x25, Key::KeyL),
    (0x26, Key::KeyJ),
    (0x27, Key::Quote),
    (0x28, Key::KeyK),
    (0x29, Key::Semicolon),
    (0x2A, Key::Backslash),
    (0x2B, Key::Comma),
    (0x2C, Key::Slash),
    (0x2D, Key::KeyN),
    (0x2E, Key::KeyM),
    (0x2F, Key::Period),
    (0x30, Key::Tab),
    (0x31, Key::Space),
    (0x32, Key::Backquote),
    // kVK_Delete is the backspace key.
    (0x33, Key::Backspace),
    (0x35, Key::Escape),
    (0x36, Key::MetaRight),
    (0x37, Key::MetaLeft),
    // kVK_Shift. The AppKit host also reports both shift keys, merged into
    // one logical modifier, under this code.
    (0x38, Key::ShiftLeft),
    (0x39, Key::CapsLock),
    (0x3A, Key::AltLeft),
    (0x3B, Key::ControlLeft),
    (0x3C, Key::ShiftRight),
    (0x3D, Key::AltRight),
    (0x3E, Key::ControlRight),
    (0x3F, Key::Fn),
    (0x40, Key::F17),
    (0x41, Key::NumpadDecimal),
    (0x43, Key::NumpadMultiply),
    (0x45, Key::NumpadAdd),
    // kVK_ANSI_KeypadClear sits where NumLock is on PC keypads.
    (0x47, Key::NumLock),
    (0x48, Key::AudioVolumeUp),
    (0x49, Key::AudioVolumeDown),
    (0x4A, Key::AudioVolumeMute),
    (0x4B, Key::NumpadDivide),
    (0x4C, Key::NumpadEnter),
    (0x4E, Key::NumpadSubtract),
    (0x4F, Key::F18),
    (0x50, Key::F19),
    (0x51, Key::NumpadEqual),
    (0x52, Key::Numpad0),
    (0x53, Key::Numpad1),
    (0x54, Key::Numpad2),
    (0x55, Key::Numpad3),
    (0x56, Key::Numpad4),
    (0x57, Key::Numpad5),
    (0x58, Key::Numpad6),
    (0x59, Key::Numpad7),
    (0x5A, Key::F20),
    (0x5B, Key::Numpad8),
    (0x5C, Key::Numpad9),
    (0x5D, Key::IntlYen),
    // kVK_JIS_Underscore.
    (0x5E, Key::IntlRo),
    (0x5F, Key::NumpadComma),
    (0x60, Key::F5),
    (0x61, Key::F6),
    (0x62, Key::F7),
    (0x63, Key::F3),
    (0x64, Key::F8),
    (0x65, Key::F9),
    // kVK_JIS_Eisu and kVK_JIS_Kana.
    (0x66, Key::Lang2),
    (0x67, Key::F11),
    (0x68, Key::Lang1),
    (0x69, Key::F13),
    (0x6A, Key::F16),
    (0x6B, Key::F14),
    (0x6D, Key::F10),
    (0x6E, Key::ContextMenu),
    (0x6F, Key::F12),
    (0x71, Key::F15),
    // kVK_Help occupies the Insert position on Apple extended keyboards.
    (0x72, Key::Insert),
    (0x73, Key::Home),
    (0x74, Key::PageUp),
    // kVK_ForwardDelete.
    (0x75, Key::Delete),
    (0x76, Key::F4),
    (0x77, Key::End),
    (0x78, Key::F2),
    (0x79, Key::PageDown),
    (0x7A, Key::F1),
    (0x7B, Key::ArrowLeft),
    (0x7C, Key::ArrowRight),
    (0x7D, Key::ArrowDown),
    (0x7E, Key::ArrowUp),
];

/// The portable key for a macOS virtual key code, or `None` for codes with
/// no physical key assigned.
pub fn key(code: u16) -> Option<Key> {
    TABLE.iter().find(|(c, _)| *c == code).map(|(_, k)| *k)
}

/// The physical layout of an Apple keyboard (Carbon `PhysicalKeyboardLayoutType`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Layout {
    /// ANSI (US) keyboards, and the assumption when the layout is unknown.
    #[default]
    Ansi,
    /// ISO (European) keyboards, with the extra key next to left Shift.
    Iso,
    /// JIS (Japanese) keyboards. Mapped like ANSI.
    Jis,
}

/// The portable key for a virtual key code from a keyboard of `layout`.
/// For ISO keyboards the codes 0x0A and 0x32 are swapped first, so
/// [`Key::Backquote`] is always the key left of `1` and
/// [`Key::IntlBackslash`] the key next to left Shift. Every other code maps
/// as [`key`].
pub fn key_on(code: u16, layout: Layout) -> Option<Key> {
    let code = match (layout, code) {
        (Layout::Iso, 0x0A) => 0x32,
        (Layout::Iso, 0x32) => 0x0A,
        _ => code,
    };
    key(code)
}

/// The macOS virtual key code for a portable key, or `None` when no Apple
/// keyboard has that key. Gives the ANSI code (see [`key_on`]).
pub fn code(key: Key) -> Option<u16> {
    TABLE.iter().find(|(_, k)| *k == key).map(|(c, _)| *c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn table_is_a_bijection_onto_real_keys() {
        let mut codes = HashSet::new();
        let mut keys = HashSet::new();
        for &(c, k) in TABLE {
            assert!(codes.insert(c), "code {c:#x} twice");
            assert!(keys.insert(k), "{k:?} twice");
            assert_ne!(k, Key::Unidentified);
            assert_eq!(key(c), Some(k));
            assert_eq!(code(k), Some(c));
        }
        assert_eq!(TABLE.len(), 120);
    }

    #[test]
    fn known_positions() {
        // Codes the shipped game binds today, plus layout-sensitive cases.
        for (c, k, w3c) in [
            (0x0D, Key::KeyW, "KeyW"),
            (0x00, Key::KeyA, "KeyA"),
            (0x01, Key::KeyS, "KeyS"),
            (0x02, Key::KeyD, "KeyD"),
            (0x31, Key::Space, "Space"),
            (0x24, Key::Enter, "Enter"),
            (0x35, Key::Escape, "Escape"),
            (0x38, Key::ShiftLeft, "ShiftLeft"),
            (0x7B, Key::ArrowLeft, "ArrowLeft"),
            (0x7C, Key::ArrowRight, "ArrowRight"),
            (0x7D, Key::ArrowDown, "ArrowDown"),
            (0x7E, Key::ArrowUp, "ArrowUp"),
            (0x32, Key::Backquote, "Backquote"),
            (0x0A, Key::IntlBackslash, "IntlBackslash"),
            (0x33, Key::Backspace, "Backspace"),
            (0x75, Key::Delete, "Delete"),
            (0x4C, Key::NumpadEnter, "NumpadEnter"),
            (0x37, Key::MetaLeft, "MetaLeft"),
            (0x3A, Key::AltLeft, "AltLeft"),
        ] {
            assert_eq!(key(c), Some(k));
            assert_eq!(k.code(), w3c);
        }
        // Unassigned codes stay unmapped rather than guessed.
        for c in [0x34, 0x42, 0x44, 0x46, 0x4D, 0x6C, 0x70, 0x7F, 0xFFFF] {
            assert_eq!(key(c), None, "{c:#x}");
        }
    }

    #[test]
    fn iso_keyboards_swap_section_and_grave() {
        // Physical position -> raw AppKit code on each layout.
        let left_of_one = [
            (Layout::Ansi, 0x32),
            (Layout::Iso, 0x0A),
            (Layout::Jis, 0x32),
        ];
        for (layout, raw) in left_of_one {
            assert_eq!(key_on(raw, layout), Some(Key::Backquote), "{layout:?}");
        }
        // The extra ISO key next to left Shift.
        assert_eq!(key_on(0x32, Layout::Iso), Some(Key::IntlBackslash));
        // ANSI keeps the table, which is what `key` and the host use.
        assert_eq!(key_on(0x0A, Layout::Ansi), Some(Key::IntlBackslash));
        assert_eq!(key_on(0x0A, Layout::Ansi), key(0x0A));
        assert_eq!(Layout::default(), Layout::Ansi);
        // Nothing else moves, on any layout.
        for layout in [Layout::Ansi, Layout::Iso, Layout::Jis] {
            for &(c, k) in TABLE {
                if c != 0x0A && c != 0x32 {
                    assert_eq!(key_on(c, layout), Some(k), "{c:#x} {layout:?}");
                }
            }
            assert_eq!(key_on(0x2A, layout), Some(Key::Backslash));
            assert_eq!(key_on(0x34, layout), None);
        }
    }
}
