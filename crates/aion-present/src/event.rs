//! Portable window and input events.
//!
//! Each backend translates its native events at the edge (AppKit virtual
//! key codes on macOS, evdev/XKB key codes on Wayland, `KeyboardEvent.code`
//! in the browser) into these types. Game bindings are written once against
//! [`Key`].
//!
//! ## Why W3C `code` names keyed by USB HID usage
//!
//! [`Key`] names a *physical* key position, not the character it produces.
//! The variant set and spelling follow the W3C UI Events
//! `KeyboardEvent.code` specification, which defines each position by its
//! USB HID keyboard usage (page 0x07):
//!
//! * the browser adapter already passes these exact strings through, so the
//!   web player and native players share one identity with no table;
//! * every OS publishes a mapping from its scan codes to HID usages (macOS
//!   virtual key codes, Linux evdev codes), so each backend needs one
//!   static table and nothing else;
//! * the names are stable, documented and layout-independent: `KeyW` is the
//!   key right of `Tab`'s row start on QWERTY, AZERTY and Dvorak alike.
//!
//! Text input is carried separately (the `text` of [`WindowEvent::Key`]),
//! because it depends on the layout and modifiers.
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Pointer contact phase, in the window's logical coordinate space.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerPhase {
    /// Contact began (primary button pressed).
    Down,
    /// Contact moved while held.
    Drag,
    /// Contact ended (primary button released).
    Up,
}

/// A portable window event. New variants may be added (resize, scale or
/// output changes), so matches need a wildcard arm.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum WindowEvent {
    /// A physical key changed state.
    Key {
        /// Physical position. [`Key::Unidentified`] when the backend has no
        /// mapping for the native code.
        key: Key,
        /// The backend's native code, for diagnostics only. Never bind on it:
        /// its meaning differs per platform.
        native: u32,
        /// Pressed (`true`) or released.
        down: bool,
        /// Auto-repeat from the OS. Only ever true on a down edge.
        repeat: bool,
        /// Characters the key produced, without modifiers applied where the
        /// platform allows. May be empty.
        text: String,
    },
    /// Primary pointer position in logical points, origin at the top left of
    /// the content area.
    Pointer {
        /// Logical points from the left edge.
        x: f64,
        /// Logical points from the top edge.
        y: f64,
        /// Contact phase.
        phase: PointerPhase,
    },
    /// On loss, the host should cancel active actions before accepting new
    /// input.
    Focus(bool),
    /// The user asked to close the window or quit the application.
    Quit,
}

/// An event with its host timestamp.
///
/// `at_us` is microseconds in the host's [`TimeDomain`]: the event's own
/// timestamp where the platform supplies one *and* the adapter has mapped
/// it into that domain, otherwise the time it was observed. Each backend's
/// `host_time_us()` reads the same clock, so "now" and event times are
/// directly comparable. Hosts use it only to order local input, never as
/// simulation state.
#[derive(Clone, Debug, PartialEq)]
pub struct Timed<E = WindowEvent> {
    /// The event.
    pub event: E,
    /// Microseconds in the host's [`TimeDomain`].
    pub at_us: u64,
}

/// The clock a timestamp is expressed in.
///
/// A domain is a *normalised result*: every value labelled with it has
/// already been converted into that clock by the adapter. A raw platform
/// stamp is not in a domain just because its documentation mentions one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum TimeDomain {
    /// Linux `CLOCK_MONOTONIC`, after normalisation by the adapter:
    ///
    /// * Wayland input events carry 32-bit milliseconds with an undefined
    ///   base that wrap after about 49.7 days. Never widen them directly:
    ///   unwrap with [`WrappingMillis`] and map them to `CLOCK_MONOTONIC`
    ///   by an offset measured on receipt, or use the observation time.
    /// * `wp_presentation` feedback is in the clock its `clock_id` event
    ///   advertises, and Vulkan present timing reports a time domain per
    ///   result. Check both ([`TimeDomain::from_clock_id`]); convert a
    ///   stamp from another clock or leave that stage out (`None`) and
    ///   record why, never label it `Monotonic`.
    /// * DRM vblank timestamps and Vulkan timestamps mapped through
    ///   calibration to `CLOCK_MONOTONIC` qualify as they are.
    Monotonic,
    /// Apple `mach_absolute_time` uptime: `NSEvent.timestamp`,
    /// `NSProcessInfo.systemUptime`, `CACurrentMediaTime`.
    MachAbsolute,
    /// The browser's `performance.now()` time origin.
    Performance,
}

impl TimeDomain {
    /// The domain for a Linux `clockid_t`, as advertised by
    /// `wp_presentation.clock_id`: `CLOCK_MONOTONIC` (1) is
    /// [`TimeDomain::Monotonic`]. Every other clock (`CLOCK_REALTIME`,
    /// `CLOCK_MONOTONIC_RAW`, `CLOCK_BOOTTIME`, ...) gives `None`: its
    /// stamps must be converted or omitted, not compared with monotonic
    /// ones.
    pub const fn from_clock_id(clock_id: u32) -> Option<Self> {
        match clock_id {
            1 => Some(Self::Monotonic),
            _ => None,
        }
    }
}

/// Extends wrapping 32-bit millisecond stamps (Wayland input `time`) to a
/// continuous count, so ordering survives the wrap.
///
/// The first stamp is returned unchanged. Each later stamp is placed within
/// ±2³¹ ms of the newest stamp seen so far, so a stamp just after a wrap
/// lands after it and an older, late stamp lands before it without moving
/// the newest. The result is still in the source's undefined base; the
/// adapter maps it to its [`TimeDomain`] by an offset.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WrappingMillis {
    newest: Option<i64>,
}

impl WrappingMillis {
    /// The continuous value of `stamp`, in milliseconds.
    pub fn extend(&mut self, stamp: u32) -> i64 {
        let Some(newest) = self.newest else {
            self.newest = Some(i64::from(stamp));
            return i64::from(stamp);
        };
        // Signed distance from the newest stamp, modulo 2^32.
        let delta = stamp.wrapping_sub(newest as u32) as i32;
        let value = newest + i64::from(delta);
        if value > newest {
            self.newest = Some(value);
        }
        value
    }
}

macro_rules! keys {
    ($($(#[$m:meta])* $name:ident = $code:literal, $hid:expr;)*) => {
        /// A physical key position. Variant names and [`Key::code`] are the
        /// W3C `KeyboardEvent.code` values; see the module docs.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        #[non_exhaustive]
        pub enum Key {
            $(#[doc = concat!("W3C code `", $code, "`.")] $(#[$m])* $name,)*
        }

        impl Key {
            /// Every key, in declaration order.
            pub const ALL: &[Key] = &[$(Key::$name,)*];

            /// The W3C `KeyboardEvent.code` string, as the browser reports it.
            pub const fn code(self) -> &'static str {
                match self {
                    $(Key::$name => $code,)*
                }
            }

            /// USB HID usage ID on the keyboard/keypad page (0x07), or `None`
            /// for keys without one (`Fn`, `Unidentified`).
            pub const fn hid_usage(self) -> Option<u16> {
                match self {
                    $(Key::$name => $hid,)*
                }
            }

            /// Parse a W3C `KeyboardEvent.code` string.
            pub fn from_code(code: &str) -> Option<Self> {
                match code {
                    $($code => Some(Key::$name),)*
                    _ => None,
                }
            }
        }
    };
}

keys! {
    /// No mapping for the native code.
    Unidentified = "Unidentified", None;
    KeyA = "KeyA", Some(0x04);
    KeyB = "KeyB", Some(0x05);
    KeyC = "KeyC", Some(0x06);
    KeyD = "KeyD", Some(0x07);
    KeyE = "KeyE", Some(0x08);
    KeyF = "KeyF", Some(0x09);
    KeyG = "KeyG", Some(0x0A);
    KeyH = "KeyH", Some(0x0B);
    KeyI = "KeyI", Some(0x0C);
    KeyJ = "KeyJ", Some(0x0D);
    KeyK = "KeyK", Some(0x0E);
    KeyL = "KeyL", Some(0x0F);
    KeyM = "KeyM", Some(0x10);
    KeyN = "KeyN", Some(0x11);
    KeyO = "KeyO", Some(0x12);
    KeyP = "KeyP", Some(0x13);
    KeyQ = "KeyQ", Some(0x14);
    KeyR = "KeyR", Some(0x15);
    KeyS = "KeyS", Some(0x16);
    KeyT = "KeyT", Some(0x17);
    KeyU = "KeyU", Some(0x18);
    KeyV = "KeyV", Some(0x19);
    KeyW = "KeyW", Some(0x1A);
    KeyX = "KeyX", Some(0x1B);
    KeyY = "KeyY", Some(0x1C);
    KeyZ = "KeyZ", Some(0x1D);
    Digit1 = "Digit1", Some(0x1E);
    Digit2 = "Digit2", Some(0x1F);
    Digit3 = "Digit3", Some(0x20);
    Digit4 = "Digit4", Some(0x21);
    Digit5 = "Digit5", Some(0x22);
    Digit6 = "Digit6", Some(0x23);
    Digit7 = "Digit7", Some(0x24);
    Digit8 = "Digit8", Some(0x25);
    Digit9 = "Digit9", Some(0x26);
    Digit0 = "Digit0", Some(0x27);
    Enter = "Enter", Some(0x28);
    Escape = "Escape", Some(0x29);
    Backspace = "Backspace", Some(0x2A);
    Tab = "Tab", Some(0x2B);
    Space = "Space", Some(0x2C);
    Minus = "Minus", Some(0x2D);
    Equal = "Equal", Some(0x2E);
    BracketLeft = "BracketLeft", Some(0x2F);
    BracketRight = "BracketRight", Some(0x30);
    Backslash = "Backslash", Some(0x31);
    Semicolon = "Semicolon", Some(0x33);
    Quote = "Quote", Some(0x34);
    Backquote = "Backquote", Some(0x35);
    Comma = "Comma", Some(0x36);
    Period = "Period", Some(0x37);
    Slash = "Slash", Some(0x38);
    CapsLock = "CapsLock", Some(0x39);
    F1 = "F1", Some(0x3A);
    F2 = "F2", Some(0x3B);
    F3 = "F3", Some(0x3C);
    F4 = "F4", Some(0x3D);
    F5 = "F5", Some(0x3E);
    F6 = "F6", Some(0x3F);
    F7 = "F7", Some(0x40);
    F8 = "F8", Some(0x41);
    F9 = "F9", Some(0x42);
    F10 = "F10", Some(0x43);
    F11 = "F11", Some(0x44);
    F12 = "F12", Some(0x45);
    PrintScreen = "PrintScreen", Some(0x46);
    ScrollLock = "ScrollLock", Some(0x47);
    Pause = "Pause", Some(0x48);
    /// Labelled Help on older Mac keyboards.
    Insert = "Insert", Some(0x49);
    Home = "Home", Some(0x4A);
    PageUp = "PageUp", Some(0x4B);
    /// Forward delete.
    Delete = "Delete", Some(0x4C);
    End = "End", Some(0x4D);
    PageDown = "PageDown", Some(0x4E);
    ArrowRight = "ArrowRight", Some(0x4F);
    ArrowLeft = "ArrowLeft", Some(0x50);
    ArrowDown = "ArrowDown", Some(0x51);
    ArrowUp = "ArrowUp", Some(0x52);
    /// Labelled Clear on Mac keypads.
    NumLock = "NumLock", Some(0x53);
    NumpadDivide = "NumpadDivide", Some(0x54);
    NumpadMultiply = "NumpadMultiply", Some(0x55);
    NumpadSubtract = "NumpadSubtract", Some(0x56);
    NumpadAdd = "NumpadAdd", Some(0x57);
    NumpadEnter = "NumpadEnter", Some(0x58);
    Numpad1 = "Numpad1", Some(0x59);
    Numpad2 = "Numpad2", Some(0x5A);
    Numpad3 = "Numpad3", Some(0x5B);
    Numpad4 = "Numpad4", Some(0x5C);
    Numpad5 = "Numpad5", Some(0x5D);
    Numpad6 = "Numpad6", Some(0x5E);
    Numpad7 = "Numpad7", Some(0x5F);
    Numpad8 = "Numpad8", Some(0x60);
    Numpad9 = "Numpad9", Some(0x61);
    Numpad0 = "Numpad0", Some(0x62);
    NumpadDecimal = "NumpadDecimal", Some(0x63);
    /// The extra key next to left Shift on ISO keyboards (ISO § on Macs).
    IntlBackslash = "IntlBackslash", Some(0x64);
    ContextMenu = "ContextMenu", Some(0x65);
    Power = "Power", Some(0x66);
    NumpadEqual = "NumpadEqual", Some(0x67);
    F13 = "F13", Some(0x68);
    F14 = "F14", Some(0x69);
    F15 = "F15", Some(0x6A);
    F16 = "F16", Some(0x6B);
    F17 = "F17", Some(0x6C);
    F18 = "F18", Some(0x6D);
    F19 = "F19", Some(0x6E);
    F20 = "F20", Some(0x6F);
    F21 = "F21", Some(0x70);
    F22 = "F22", Some(0x71);
    F23 = "F23", Some(0x72);
    F24 = "F24", Some(0x73);
    Help = "Help", Some(0x75);
    AudioVolumeMute = "AudioVolumeMute", Some(0x7F);
    AudioVolumeUp = "AudioVolumeUp", Some(0x80);
    AudioVolumeDown = "AudioVolumeDown", Some(0x81);
    NumpadComma = "NumpadComma", Some(0x85);
    IntlRo = "IntlRo", Some(0x87);
    KanaMode = "KanaMode", Some(0x88);
    IntlYen = "IntlYen", Some(0x89);
    Convert = "Convert", Some(0x8A);
    NonConvert = "NonConvert", Some(0x8B);
    /// Hangul/English toggle, or Kana on Mac JIS keyboards.
    Lang1 = "Lang1", Some(0x90);
    /// Hanja conversion, or Eisu on Mac JIS keyboards.
    Lang2 = "Lang2", Some(0x91);
    ControlLeft = "ControlLeft", Some(0xE0);
    ShiftLeft = "ShiftLeft", Some(0xE1);
    /// Option on Mac keyboards.
    AltLeft = "AltLeft", Some(0xE2);
    /// Command on Mac keyboards, Windows/Super elsewhere.
    MetaLeft = "MetaLeft", Some(0xE3);
    ControlRight = "ControlRight", Some(0xE4);
    ShiftRight = "ShiftRight", Some(0xE5);
    AltRight = "AltRight", Some(0xE6);
    MetaRight = "MetaRight", Some(0xE7);
    /// The Fn key. Handled in keyboard firmware on most hardware and has no
    /// keyboard-page HID usage.
    Fn = "Fn", None;
}

impl Key {
    /// The key for a USB HID keyboard-page usage ID, or `None` for a usage
    /// with no key here.
    ///
    /// Usage 0x32 (Keyboard Non-US # and ~) is accepted as an alias of
    /// [`Key::Backslash`]: W3C UI Events (§ 2.1.4) assigns both it and 0x31
    /// to `Backslash`, the key above Enter on US and ISO keyboards. The
    /// reverse mapping, [`Key::hid_usage`], always gives 0x31.
    pub fn from_hid_usage(usage: u16) -> Option<Self> {
        let usage = if usage == 0x32 { 0x31 } else { usage };
        Self::ALL
            .iter()
            .copied()
            .find(|k| k.hid_usage() == Some(usage))
    }
}

impl Serialize for Key {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.code())
    }
}

impl<'de> Deserialize<'de> for Key {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let code = <std::borrow::Cow<'de, str>>::deserialize(d)?;
        Key::from_code(&code)
            .ok_or_else(|| serde::de::Error::custom(format!("unknown key code {code:?}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn codes_and_usages_are_unique_and_round_trip() {
        let mut codes = HashSet::new();
        let mut usages = HashSet::new();
        for &k in Key::ALL {
            assert!(codes.insert(k.code()), "duplicate code {}", k.code());
            assert_eq!(Key::from_code(k.code()), Some(k));
            if let Some(u) = k.hid_usage() {
                assert!(usages.insert(u), "duplicate usage {u:#x}");
                assert_eq!(Key::from_hid_usage(u), Some(k));
            }
            let json = serde_json::to_string(&k).unwrap();
            assert_eq!(json, format!("\"{}\"", k.code()));
            assert_eq!(serde_json::from_str::<Key>(&json).unwrap(), k);
        }
        assert_eq!(Key::from_code("KeyW").map(Key::hid_usage), Some(Some(0x1A)));
        assert_eq!(Key::from_code("keyw"), None);
        assert!(serde_json::from_str::<Key>("\"NotAKey\"").is_err());
        assert_eq!(Key::Fn.hid_usage(), None);
    }

    #[test]
    fn hid_usages_match_fixed_fixtures() {
        // Independent of the table round trip: values from the HID usage
        // tables (keyboard page 0x07) and W3C UI Events.
        for (usage, key) in [
            (0x04, Key::KeyA),
            (0x1A, Key::KeyW),
            (0x31, Key::Backslash),
            (0x32, Key::Backslash),
            (0x35, Key::Backquote),
            (0x64, Key::IntlBackslash),
            (0x87, Key::IntlRo),
            (0xE5, Key::ShiftRight),
        ] {
            assert_eq!(Key::from_hid_usage(usage), Some(key), "{usage:#x}");
        }
        assert_eq!(Key::Backslash.hid_usage(), Some(0x31));
        for usage in [0x00, 0x01, 0x03, 0x74, 0xE8, 0xFFFF] {
            assert_eq!(Key::from_hid_usage(usage), None, "{usage:#x}");
        }
    }

    #[test]
    fn wrapping_millis_keep_order_across_the_wrap() {
        let mut w = WrappingMillis::default();
        let start = u32::MAX - 15;
        assert_eq!(w.extend(start), i64::from(start));
        let after = w.extend(16);
        assert_eq!(after, i64::from(u32::MAX) + 17);
        assert!(after > i64::from(start));
        // Naively widening the same stamps reverses their order.
        assert!(u64::from(16u32) < u64::from(start));
        // A late event from before the wrap stays before it.
        let late = w.extend(u32::MAX - 7);
        assert_eq!(late, i64::from(u32::MAX) - 7);
        assert!(late < after);
        // The newest did not move back: the next stamp continues from it.
        assert_eq!(w.extend(20), after + 4);
        // Equal stamps are equal.
        assert_eq!(w.extend(20), after + 4);
        // A second wrap.
        let mut w = WrappingMillis::default();
        let mut t = 0u32;
        let mut last = w.extend(t);
        for _ in 0..10 {
            t = t.wrapping_add(1 << 30);
            let v = w.extend(t);
            assert_eq!(v - last, 1 << 30);
            last = v;
        }
        assert!(last > i64::from(u32::MAX) * 2);
    }

    #[test]
    fn only_clock_monotonic_is_the_monotonic_domain() {
        assert_eq!(TimeDomain::from_clock_id(1), Some(TimeDomain::Monotonic));
        // CLOCK_REALTIME, CLOCK_MONOTONIC_RAW, CLOCK_BOOTTIME, unknown.
        for id in [0, 4, 7, 11, u32::MAX] {
            assert_eq!(TimeDomain::from_clock_id(id), None, "{id}");
        }
    }
}
