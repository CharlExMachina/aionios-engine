fn main() -> anyhow::Result<()> {
    #[cfg(target_os = "macos")]
    appkit::run()?;
    Ok(())
}

#[cfg(target_os = "macos")]
mod appkit {
    use aion_metal::{device, modifiers::flags, window};
    use aion_present::{Key, PointerPhase, Timed, WindowEvent};
    use anyhow::{Result, ensure};
    use objc2::{MainThreadMarker, rc::Retained};
    use objc2_app_kit::{NSApplication, NSEvent, NSEventModifierFlags, NSEventType};
    use objc2_foundation::{NSPoint, NSString};

    fn key(kind: NSEventType, flags: u64, at: f64, text: &str, code: u16) -> Retained<NSEvent> {
        let text = NSString::from_str(text);
        NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            kind,
            NSPoint::new(0., 0.),
            NSEventModifierFlags(flags as usize),
            at,
            0,
            None,
            &text,
            &text,
            false,
            code,
        )
        .expect("AppKit builds key events")
    }

    fn press(at: f64, x: f64, y: f64) -> Retained<NSEvent> {
        NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            NSEventType::LeftMouseDown,
            NSPoint::new(x, y),
            NSEventModifierFlags(0),
            at,
            0,
            None,
            0,
            1,
            1.,
        )
        .expect("AppKit builds mouse events")
    }

    fn translates_posted_events(window: &mut window::Window) -> Result<()> {
        let app = NSApplication::sharedApplication(MainThreadMarker::new().unwrap());
        let at = 12.5;
        for event in [
            key(NSEventType::KeyDown, 0, at, "a", 0x00),
            key(NSEventType::KeyUp, 0, at, "a", 0x00),
            key(
                NSEventType::FlagsChanged,
                flags::SHIFT | flags::RIGHT_SHIFT,
                at,
                "",
                0x3C,
            ),
            key(NSEventType::FlagsChanged, 0, at, "", 0x3C),
            press(at, 10., 150.),
            key(NSEventType::KeyDown, flags::COMMAND, at, "q", 0x0C),
        ] {
            app.postEvent_atStart(&event, false);
        }
        let mut events = Vec::new();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while !events.iter().any(|e: &Timed| e.event == WindowEvent::Quit)
            && std::time::Instant::now() < deadline
        {
            window.poll(|e| {
                if !matches!(e.event, WindowEvent::Focus(_)) {
                    events.push(e)
                }
            });
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let (_, h) = window.points();
        let key = |key, native, down, text: &str| Timed {
            event: WindowEvent::Key {
                key,
                native,
                down,
                repeat: false,
                text: text.into(),
            },
            at_us: 12_500_000,
        };
        let expected = [
            key(Key::KeyA, 0x00, true, "a"),
            key(Key::KeyA, 0x00, false, "a"),
            key(Key::ShiftRight, 0x3C, true, ""),
            key(Key::ShiftRight, 0x3C, false, ""),
            Timed {
                event: WindowEvent::Pointer {
                    x: 10.,
                    y: h - 150.,
                    phase: PointerPhase::Down,
                },
                at_us: 12_500_000,
            },
            Timed {
                event: WindowEvent::Quit,
                at_us: 12_500_000,
            },
        ];
        ensure!(events == expected, "{events:#?}");
        Ok(())
    }

    pub fn run() -> Result<()> {
        let mut window = window::Window::open("aion-metal AppKit check", 320., 200.)?;
        ensure!(window.is_open(), "window is not open");
        let before = window::host_time_us();
        translates_posted_events(&mut window)?;
        ensure!(
            window::host_time_us() >= before,
            "host clock went backwards"
        );
        let surface = window.surface(&device::instance())?;
        window.close();
        ensure!(!window.is_open(), "window still open after close");
        drop(window);
        drop(surface);
        Ok(())
    }
}
