fn main() -> anyhow::Result<()> {
    #[cfg(target_os = "macos")]
    appkit::run()?;
    Ok(())
}

#[cfg(target_os = "macos")]
mod appkit {
    use aion_metal::device::{Gpu, TextureDesc};
    use aion_metal::display::{self, Signal};
    use aion_metal::format::Format;
    use aion_metal::present::{self, PresentPass};
    use aion_metal::{modifiers::flags, window};
    use aion_present::{Key, PointerPhase, Preferences, Timed, WindowEvent};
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
        for (w, h) in [
            (0., 200.),
            (320., f64::NAN),
            (-320., 200.),
            (f64::INFINITY, 1.),
        ] {
            ensure!(
                window::Window::open("refused", w, h).is_err(),
                "a {w}x{h} window opened"
            );
        }
        let mut window = window::Window::open("aion-metal AppKit check", 320., 200.)?;
        ensure!(window.is_open(), "window is not open");
        let before = window::host_time_us();
        translates_posted_events(&mut window)?;
        ensure!(
            window::host_time_us() >= before,
            "host clock went backwards"
        );
        for hdr in [false, true] {
            presents_a_drawable(&window, hdr)?;
        }
        window.close();
        ensure!(!window.is_open(), "window still open after close");
        drop(window);
        Ok(())
    }

    fn presents_a_drawable(window: &window::Window, hdr: bool) -> Result<()> {
        let gpu = Gpu::new()?;
        let prefs = Preferences {
            hdr,
            ..Default::default()
        };
        let out = display::negotiate(window.screen_edr(), prefs);
        let (w, h) = window.pixels();
        window.configure(&gpu, &display::configuration(&out, w, h)?);
        let layer = window.layer_state();
        let edr = out.signal == Signal::Edr;
        let pixel = match out.format {
            Format::Rgba16Float => 115,
            _ => 80,
        };
        ensure!(
            layer.wants_edr == edr
                && layer.pixel_format == pixel
                && layer.colorspace.as_deref() == Some(out.color_space.name()),
            "{layer:?} does not carry {out:?}"
        );
        let scene = gpu.texture(TextureDesc {
            width: w,
            height: h,
            format: Format::Rgba16Float,
            mips: 1,
            samples: 1,
        })?;
        let half: Vec<u8> = (0..w * h)
            .flat_map(|_| [0x00, 0x38, 0x00, 0x38, 0x00, 0x38, 0x00, 0x3c])
            .collect();
        gpu.write_texture(&scene, 0, &half)?;
        let pass = PresentPass::new(&gpu, &out)?;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        let drawable = loop {
            match window.acquire()? {
                window::Acquire::Ready(d) => break d,
                _ if std::time::Instant::now() < deadline => {
                    std::thread::sleep(std::time::Duration::from_millis(5))
                }
                _ => anyhow::bail!("no drawable within two seconds"),
            }
        };
        ensure!(
            (drawable.target().width(), drawable.target().height()) == (w, h)
                && drawable.target().format() == out.format,
            "drawable does not match the configuration"
        );
        let mut encoder = gpu.encoder()?;
        pass.draw(&mut encoder, drawable.target(), &scene, None, None)?;
        gpu.submit(encoder)?;
        let shown = present::read(&gpu, drawable.target())?;
        let want = out.target().encode([0.5; 3]);
        ensure!(
            shown.iter().all(
                |p| (0..3).all(|c| (f64::from(p[c]) - want[c]).abs() < 2. / 255.) && p[3] == 1.
            ),
            "presented {:?}, expected {want:?}",
            shown[0]
        );
        ensure!(
            drawable.present(&Gpu::new()?).is_err(),
            "a drawable was presented on another Gpu's queue"
        );
        let drawable = loop {
            match window.acquire()? {
                window::Acquire::Ready(d) => break d,
                _ if std::time::Instant::now() < deadline => {
                    std::thread::sleep(std::time::Duration::from_millis(5))
                }
                _ => anyhow::bail!("no second drawable within two seconds"),
            }
        };
        let mut encoder = gpu.encoder()?;
        pass.draw(&mut encoder, drawable.target(), &scene, None, None)?;
        gpu.submit(encoder)?;
        drawable.present(&gpu)?;
        gpu.wait()
    }
}
