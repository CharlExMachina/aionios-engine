use super::*;

fn evdev_key(code: u32) -> Key {
    match code {
        1 => Key::Escape,
        2 => Key::Digit1,
        3 => Key::Digit2,
        4 => Key::Digit3,
        5 => Key::Digit4,
        6 => Key::Digit5,
        7 => Key::Digit6,
        8 => Key::Digit7,
        9 => Key::Digit8,
        10 => Key::Digit9,
        11 => Key::Digit0,
        12 => Key::Minus,
        13 => Key::Equal,
        14 => Key::Backspace,
        15 => Key::Tab,
        16 => Key::KeyQ,
        17 => Key::KeyW,
        18 => Key::KeyE,
        19 => Key::KeyR,
        20 => Key::KeyT,
        21 => Key::KeyY,
        22 => Key::KeyU,
        23 => Key::KeyI,
        24 => Key::KeyO,
        25 => Key::KeyP,
        26 => Key::BracketLeft,
        27 => Key::BracketRight,
        28 => Key::Enter,
        29 => Key::ControlLeft,
        30 => Key::KeyA,
        31 => Key::KeyS,
        32 => Key::KeyD,
        33 => Key::KeyF,
        34 => Key::KeyG,
        35 => Key::KeyH,
        36 => Key::KeyJ,
        37 => Key::KeyK,
        38 => Key::KeyL,
        39 => Key::Semicolon,
        40 => Key::Quote,
        41 => Key::Backquote,
        42 => Key::ShiftLeft,
        43 => Key::Backslash,
        44 => Key::KeyZ,
        45 => Key::KeyX,
        46 => Key::KeyC,
        47 => Key::KeyV,
        48 => Key::KeyB,
        49 => Key::KeyN,
        50 => Key::KeyM,
        51 => Key::Comma,
        52 => Key::Period,
        53 => Key::Slash,
        54 => Key::ShiftRight,
        55 => Key::NumpadMultiply,
        56 => Key::AltLeft,
        57 => Key::Space,
        58 => Key::CapsLock,
        59 => Key::F1,
        60 => Key::F2,
        61 => Key::F3,
        62 => Key::F4,
        63 => Key::F5,
        64 => Key::F6,
        65 => Key::F7,
        66 => Key::F8,
        67 => Key::F9,
        68 => Key::F10,
        69 => Key::NumLock,
        70 => Key::ScrollLock,
        71 => Key::Numpad7,
        72 => Key::Numpad8,
        73 => Key::Numpad9,
        74 => Key::NumpadSubtract,
        75 => Key::Numpad4,
        76 => Key::Numpad5,
        77 => Key::Numpad6,
        78 => Key::NumpadAdd,
        79 => Key::Numpad1,
        80 => Key::Numpad2,
        81 => Key::Numpad3,
        82 => Key::Numpad0,
        83 => Key::NumpadDecimal,
        86 => Key::IntlBackslash,
        87 => Key::F11,
        88 => Key::F12,
        96 => Key::NumpadEnter,
        97 => Key::ControlRight,
        98 => Key::NumpadDivide,
        99 => Key::PrintScreen,
        100 => Key::AltRight,
        102 => Key::Home,
        103 => Key::ArrowUp,
        104 => Key::PageUp,
        105 => Key::ArrowLeft,
        106 => Key::ArrowRight,
        107 => Key::End,
        108 => Key::ArrowDown,
        109 => Key::PageDown,
        110 => Key::Insert,
        111 => Key::Delete,
        119 => Key::Pause,
        125 => Key::MetaLeft,
        126 => Key::MetaRight,
        127 => Key::ContextMenu,
        _ => Key::Unidentified,
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for State {
    fn event(
        state: &mut Self,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(caps),
        } = event
        {
            if !caps.contains(wl_seat::Capability::Keyboard) {
                state.release_keyboard();
            }
            if !caps.contains(wl_seat::Capability::Pointer) {
                state.release_pointer();
            }
            if caps.contains(wl_seat::Capability::Pointer) && state.pointer.is_none() {
                let pointer = seat.get_pointer(qh, ());
                state.relative = state
                    .relative_manager
                    .as_ref()
                    .map(|manager| manager.get_relative_pointer(&pointer, qh, ()));
                state.pointer = Some(pointer);
            }
            if caps.contains(wl_seat::Capability::Keyboard) && state.keyboard.is_none() {
                state.keyboard = Some(seat.get_keyboard(qh, ()));
            }
        }
    }
}

impl Dispatch<wl_pointer::WlPointer, ()> for State {
    fn event(
        state: &mut Self,
        pointer: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_pointer::Event::Enter {
                serial,
                surface_x,
                surface_y,
                ..
            } => {
                state.enter_serial = serial;
                state.last_pointer = Some((surface_x, surface_y));
                if state.captured {
                    pointer.set_cursor(serial, None, 0, 0);
                }
            }
            wl_pointer::Event::Leave { .. } => state.last_pointer = None,
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => {
                if !state.can_lock_pointer()
                    && let Some((x, y)) = state.last_pointer
                {
                    state.events.input.push(HostEvent::Look {
                        dx: surface_x - x,
                        dy: surface_y - y,
                    });
                }
                state.last_pointer = Some((surface_x, surface_y));
            }
            wl_pointer::Event::Button {
                button,
                state: WEnum::Value(pressed),
                ..
            } => {
                let button = match button {
                    272 => Button::Left,
                    273 => Button::Right,
                    274 => Button::Middle,
                    _ => return,
                };
                let down = pressed == wl_pointer::ButtonState::Pressed;
                state.events.input.push(HostEvent::Button { button, down });
            }
            wl_pointer::Event::Axis {
                axis: WEnum::Value(wl_pointer::Axis::VerticalScroll),
                value,
                ..
            } => {
                state.events.input.push(HostEvent::Wheel {
                    steps: value / 15.0,
                });
            }
            _ => {}
        }
    }
}

impl Dispatch<zwp_relative_pointer_v1::ZwpRelativePointerV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &zwp_relative_pointer_v1::ZwpRelativePointerV1,
        event: zwp_relative_pointer_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zwp_relative_pointer_v1::Event::RelativeMotion {
            dx_unaccel,
            dy_unaccel,
            ..
        } = event
            && state.captured
        {
            state.events.input.push(HostEvent::Look {
                dx: dx_unaccel,
                dy: dy_unaccel,
            });
        }
    }
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for State {
    fn event(
        state: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_keyboard::Event::Enter { .. } => {
                state.focused = true;
                state
                    .events
                    .input
                    .push(HostEvent::Window(WindowEvent::Focus(true)));
            }
            wl_keyboard::Event::Leave { .. } => {
                state.focused = false;
                state.held.clear();
                state
                    .events
                    .input
                    .push(HostEvent::Window(WindowEvent::Focus(false)));
            }
            wl_keyboard::Event::Key {
                key,
                state: WEnum::Value(key_state),
                ..
            } => {
                let down = key_state == wl_keyboard::KeyState::Pressed;
                state.key(key, down);
            }
            _ => {}
        }
    }
}

impl Dispatch<zwp_locked_pointer_v1::ZwpLockedPointerV1, ()> for State {
    fn event(
        state: &mut Self,
        lock: &zwp_locked_pointer_v1::ZwpLockedPointerV1,
        event: zwp_locked_pointer_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if state.locked.as_ref() == Some(lock) {
            state.captured = matches!(event, zwp_locked_pointer_v1::Event::Locked);
            if state.captured
                && let Some(pointer) = &state.pointer
            {
                pointer.set_cursor(state.enter_serial, None, 0, 0);
            }
        }
    }
}

impl State {
    fn key(&mut self, native: u32, down: bool) {
        let repeat = if down {
            !self.held.insert(native)
        } else {
            self.held.remove(&native);
            false
        };
        let key = evdev_key(native);
        let shift = self.held.contains(&42) || self.held.contains(&54);
        let text = if down {
            key_text(key, shift)
        } else {
            String::new()
        };
        self.events.input.push(HostEvent::Window(WindowEvent::Key {
            key,
            native,
            down,
            repeat,
            text,
        }));
    }
}

fn key_text(key: Key, shift: bool) -> String {
    match key {
        Key::Period | Key::NumpadDecimal => ".".into(),
        Key::Minus | Key::NumpadSubtract => "-".into(),
        Key::Semicolon if shift => ":".into(),
        Key::Semicolon => ";".into(),
        Key::Space => " ".into(),
        _ => {
            let code = key.code();
            if let Some(letter) = code.strip_prefix("Key") {
                return if shift {
                    letter.to_owned()
                } else {
                    letter.to_ascii_lowercase()
                };
            }
            code.strip_prefix("Digit")
                .or_else(|| code.strip_prefix("Numpad"))
                .filter(|d| d.len() == 1)
                .unwrap_or_default()
                .to_owned()
        }
    }
}

macro_rules! ignore_events {
    ($($ty:ty),*) => {
        $(impl Dispatch<$ty, ()> for State {
            fn event(_: &mut Self, _: &$ty, _: <$ty as Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
        })*
    };
}

ignore_events!(
    wl_compositor::WlCompositor,
    zwp_pointer_constraints_v1::ZwpPointerConstraintsV1,
    zwp_relative_pointer_manager_v1::ZwpRelativePointerManagerV1,
    zxdg_decoration_manager_v1::ZxdgDecorationManagerV1,
    zxdg_toplevel_decoration_v1::ZxdgToplevelDecorationV1
);
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pointer_motion_follows_confirmed_locks_and_quit_needs_no_image() {
        let (socket, _peer) = std::os::unix::net::UnixStream::pair().unwrap();
        let connection = Connection::from_socket(socket).unwrap();
        let queue = connection.new_event_queue::<State>();
        let qh = queue.handle();
        let weak = connection.backend().downgrade();
        let lock = zwp_locked_pointer_v1::ZwpLockedPointerV1::inert(weak.clone());
        let relative = zwp_relative_pointer_v1::ZwpRelativePointerV1::inert(weak.clone());
        let mut state = State {
            locked: Some(lock.clone()),
            ..Default::default()
        };
        let motion = |state: &mut State| {
            let event = zwp_relative_pointer_v1::Event::RelativeMotion {
                utime_hi: 0,
                utime_lo: 9,
                dx: 90.,
                dy: 10.,
                dx_unaccel: 5.,
                dy_unaccel: -2.,
            };
            State::event(state, &relative, event, &(), &connection, &qh);
        };
        let capture = |state: &mut State, event| {
            State::event(state, &lock, event, &(), &connection, &qh);
        };
        motion(&mut state);
        assert!(state.events.input.is_empty());
        capture(&mut state, zwp_locked_pointer_v1::Event::Locked);
        motion(&mut state);
        capture(&mut state, zwp_locked_pointer_v1::Event::Unlocked);
        motion(&mut state);
        state.unlock();
        capture(&mut state, zwp_locked_pointer_v1::Event::Locked);
        motion(&mut state);
        assert!(!state.captured);
        state.last_pointer = Some((9., 7.));
        State::event(
            &mut state,
            &wl_pointer::WlPointer::inert(weak.clone()),
            wl_pointer::Event::Motion {
                time: 1,
                surface_x: 5.,
                surface_y: 10.,
            },
            &(),
            &connection,
            &qh,
        );
        State::event(
            &mut state,
            &xdg_toplevel::XdgToplevel::inert(weak),
            xdg_toplevel::Event::Close,
            &(),
            &connection,
            &qh,
        );
        assert_eq!(
            state.events.input,
            [
                HostEvent::Look { dx: 5., dy: -2. },
                HostEvent::Look { dx: -4., dy: 3. },
                HostEvent::Window(WindowEvent::Quit)
            ]
        );
    }

    #[test]
    fn keys_cover_capture_quit_modes_and_join_addresses() {
        let mut state = State::default();
        state.key(66, true);
        state.key(66, true);
        state.key(66, false);
        state.key(66, true);
        let repeats: Vec<_> = state
            .events
            .input
            .iter()
            .map(|e| match e {
                HostEvent::Window(WindowEvent::Key {
                    key: Key::F8,
                    down,
                    repeat,
                    ..
                }) => (*down, *repeat),
                _ => panic!("unexpected input"),
            })
            .collect();
        assert_eq!(
            repeats,
            [(true, false), (true, true), (false, false), (true, false)]
        );
        assert_eq!(
            [1, 68, 87, 12, 13].map(evdev_key),
            [Key::Escape, Key::F10, Key::F11, Key::Minus, Key::Equal]
        );
        let address: String = [30, 12, 2, 52, 3, 39, 4]
            .into_iter()
            .map(|key| key_text(evdev_key(key), key == 39))
            .collect();
        assert_eq!(address, "a-1.2:3");
    }
}
