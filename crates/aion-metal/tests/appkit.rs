fn main() -> anyhow::Result<()> {
    #[cfg(target_os = "macos")]
    if std::env::args().nth(1).as_deref() == Some("--active-cover") {
        appkit::run_active_cover()?;
    } else {
        appkit::run()?;
    }
    Ok(())
}

#[cfg(target_os = "macos")]
mod appkit {
    use aion_metal::device::{Gpu, TextureDesc};
    use aion_metal::display::{self, Signal};
    use aion_metal::format::Format;
    use aion_metal::present::{self, PresentPass};
    use aion_metal::{modifiers::flags, window};
    use aion_present::device::{Device, Memory, Probe};
    use aion_present::{Key, PointerPhase, Preferences, Timed, WindowEvent};
    use anyhow::{Result, ensure};
    use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol};
    use objc2::{
        DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained, sel,
    };
    use objc2_app_kit::{
        NSApplication, NSEvent, NSEventMask, NSEventModifierFlags, NSEventType, NSWindow,
        NSWindowDidChangeOcclusionStateNotification, NSWindowOrderingMode, NSWindowStyleMask,
        NSWorkspace, NSWorkspaceDidActivateApplicationNotification,
    };
    use objc2_foundation::{
        NSDate, NSDefaultRunLoopMode, NSNotificationCenter, NSNotificationName, NSPoint, NSRect,
        NSRunLoop, NSSize, NSString,
    };
    use std::cell::Cell;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::process::{Child, ChildStdin, Command, Stdio};

    const SEND_QUIT: &str = "ObjC.import('Foundation');function run(argv){var target=$.NSAppleEventDescriptor.descriptorWithProcessIdentifier(parseInt(argv[0]));var event=$.NSAppleEventDescriptor.appleEventWithEventClassEventIDTargetDescriptorReturnIDTransactionID(0x61657674,0x71756974,target,-1,0);var error=Ref();var reply=event.sendEventWithOptionsTimeoutError(3,10,error);if(!reply||reply.isNil())return 'no reply';var code=reply.paramDescriptorForKeyword(0x6572726e);return (code&&!code.isNil())?'refused '+code.int32Value:'answered'}";
    const COVER_TITLE: &str = "aion-metal active cover";

    struct NoticeCount {
        count: Cell<u32>,
    }

    define_class!(
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "AionNoticeObserver"]
        #[ivars = NoticeCount]
        struct NoticeObserver;

        unsafe impl NSObjectProtocol for NoticeObserver {}

        impl NoticeObserver {
            #[unsafe(method(notified:))]
            fn notified(&self, _: &AnyObject) {
                self.ivars().count.set(self.ivars().count.get() + 1);
            }
        }
    );

    impl NoticeObserver {
        fn new(mtm: MainThreadMarker) -> Retained<Self> {
            let this = Self::alloc(mtm).set_ivars(NoticeCount {
                count: Cell::new(0),
            });
            unsafe { msg_send![super(this), init] }
        }

        fn count(&self) -> u32 {
            self.ivars().count.get()
        }
    }

    fn observe_notification(
        center: &NSNotificationCenter,
        observer: &NoticeObserver,
        name: &NSNotificationName,
        object: Option<&AnyObject>,
    ) {
        unsafe {
            center.addObserver_selector_name_object(observer, sel!(notified:), Some(name), object);
        }
    }

    fn unobserve_notification(center: &NSNotificationCenter, observer: &NoticeObserver) {
        unsafe {
            center.removeObserver(observer);
        }
    }

    fn pump_run_loop() {
        let run_loop = NSRunLoop::currentRunLoop();
        let future = NSDate::distantFuture();
        let _ = unsafe { run_loop.runMode_beforeDate(NSDefaultRunLoopMode, &future) };
    }

    fn wait_for_app_event(app: &NSApplication) {
        let future = NSDate::distantFuture();
        unsafe {
            let _ = app.nextEventMatchingMask_untilDate_inMode_dequeue(
                NSEventMask::Any,
                Some(&future),
                NSDefaultRunLoopMode,
                false,
            );
        }
    }

    struct NotificationWatch {
        center: Retained<NSNotificationCenter>,
        observer: Retained<NoticeObserver>,
    }

    impl NotificationWatch {
        fn occlusion(mtm: MainThreadMarker, window: &NSWindow) -> Self {
            let center = NSNotificationCenter::defaultCenter();
            let observer = NoticeObserver::new(mtm);
            observe_notification(
                &center,
                &observer,
                unsafe { NSWindowDidChangeOcclusionStateNotification },
                Some(window),
            );
            Self { center, observer }
        }

        fn workspace_activation(mtm: MainThreadMarker) -> Self {
            let center = NSWorkspace::sharedWorkspace().notificationCenter();
            let observer = NoticeObserver::new(mtm);
            observe_notification(
                &center,
                &observer,
                unsafe { NSWorkspaceDidActivateApplicationNotification },
                None,
            );
            Self { center, observer }
        }

        fn count(&self) -> u32 {
            self.observer.count()
        }

        fn wait_next_pumping(&self, window: &mut window::Window, before: u32) {
            while self.count() == before {
                pump_run_loop();
                window.poll(|_| {});
            }
        }

        fn wait_next(&self, before: u32) {
            while self.count() == before {
                pump_run_loop();
            }
        }
    }

    impl Drop for NotificationWatch {
        fn drop(&mut self) {
            unobserve_notification(&self.center, &self.observer);
        }
    }

    struct CoverProcess {
        child: Child,
        stdin: Option<ChildStdin>,
        ready: String,
    }

    impl CoverProcess {
        fn spawn() -> Result<Self> {
            let exe = std::env::current_exe()?;
            let mut child = Command::new(exe)
                .arg("--active-cover")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::inherit())
                .spawn()?;
            let stdin = child.stdin.take();
            let stdout = child
                .stdout
                .take()
                .ok_or_else(|| anyhow::anyhow!("cover helper missing stdout"))?;
            let mut guard = Self {
                child,
                stdin,
                ready: String::new(),
            };
            let mut reader = BufReader::new(stdout);
            let mut line = String::new();
            let n = reader.read_line(&mut line)?;
            ensure!(
                n > 0 && line.starts_with("READY "),
                "active cover helper failed before becoming ready: {line:?}"
            );
            guard.ready = line.trim().to_string();
            Ok(guard)
        }

        fn ready_line(&self) -> &str {
            &self.ready
        }

        fn was_active(&self) -> bool {
            self.ready.contains(" active=true ")
        }
    }

    impl Drop for CoverProcess {
        fn drop(&mut self) {
            self.stdin.take();
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }

    fn frontmost_app() -> String {
        NSWorkspace::sharedWorkspace()
            .frontmostApplication()
            .and_then(|app| app.localizedName().map(|n| n.to_string()))
            .unwrap_or_else(|| "none".to_string())
    }

    pub fn run_active_cover() -> Result<()> {
        let mut cover = window::Window::open(COVER_TITLE, 320., 200.)?;
        let mtm = MainThreadMarker::new().unwrap();
        let app = NSApplication::sharedApplication(mtm);
        let cover_ns = native_window(COVER_TITLE)?;
        let frame = cover_ns.frame();
        cover_ns.setStyleMask(NSWindowStyleMask::Borderless);
        cover_ns.setContentView(None);
        cover_ns.setOpaque(true);
        cover_ns.setFrame_display(
            NSRect::new(
                NSPoint::new(frame.origin.x - 8., frame.origin.y - 8.),
                NSSize::new(frame.size.width + 16., frame.size.height + 16.),
            ),
            true,
        );
        cover_ns.makeKeyAndOrderFront(None);
        app.activate();
        cover_ns.orderFrontRegardless();
        let watch = NotificationWatch::occlusion(mtm, &cover_ns);
        if cover.occluded() {
            watch.wait_next_pumping(&mut cover, watch.count());
        }
        ensure!(!cover.occluded(), "active cover window remained occluded");
        drop(watch);
        println!(
            "READY pid={} active={} frontmost={}",
            std::process::id(),
            app.isActive(),
            frontmost_app()
        );
        std::io::stdout().flush()?;
        std::thread::spawn(|| {
            let mut buf = [0u8; 1];
            let _ = std::io::stdin().read(&mut buf);
            std::process::exit(0);
        });
        app.run();
        Ok(())
    }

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
        while !events.iter().any(|e: &Timed| e.event == WindowEvent::Quit) {
            wait_for_app_event(&app);
            window.poll(|e| {
                if !matches!(e.event, WindowEvent::Focus(_)) {
                    events.push(e)
                }
            });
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

    fn quits(window: &mut window::Window, how: &str) -> Result<()> {
        let mut quits = 0;
        loop {
            window.poll(|e| quits += usize::from(e.event == WindowEvent::Quit));
            if quits > 0 {
                break;
            }
            pump_run_loop();
        }
        window.poll(|e| quits += usize::from(e.event == WindowEvent::Quit));
        ensure!(quits == 1, "{how} gave {quits} Quit events");
        ensure!(window.is_open(), "{how} closed the window");
        Ok(())
    }

    fn quits_on_terminate_signals_and_quit_events(window: &mut window::Window) -> Result<Child> {
        NSApplication::sharedApplication(MainThreadMarker::new().unwrap()).terminate(None);
        quits(window, "terminate:")?;
        let pid = std::process::id().to_string();
        let kill = Command::new("kill").args(["-TERM", &pid]).status()?;
        ensure!(kill.success(), "kill -TERM failed");
        quits(window, "SIGTERM")?;
        let sender = Command::new("osascript")
            .args(["-l", "JavaScript", "-e", SEND_QUIT, &pid])
            .stdout(Stdio::piped())
            .spawn()?;
        quits(window, "a quit Apple event")?;
        let mut sender = sender;
        ensure!(
            sender.try_wait()?.is_none(),
            "the quit Apple event was answered before the window closed"
        );
        Ok(sender)
    }

    fn opens_in_front_of_active_process() -> Result<()> {
        let mtm = MainThreadMarker::new().unwrap();
        let cover = CoverProcess::spawn()?;
        let cover_was_active = cover.was_active();
        let cover_ready = cover.ready_line().to_string();
        let active_watch = NotificationWatch::workspace_activation(mtm);
        let active_before = active_watch.count();
        let title = "aion-metal front check";
        let mut window = window::Window::open(title, 320., 200.)?;
        ensure!(window.is_open(), "front-check window is not open");
        let ns = native_window(title)?;
        let occ_at_open = ns.occlusionState().0;
        let watch = NotificationWatch::occlusion(mtm, &ns);
        if window.occluded() {
            watch.wait_next_pumping(&mut window, watch.count());
        }
        let occ_after_open = ns.occlusionState().0;
        println!(
            "appkit: front_check cover=[{cover_ready}] occ_at_open={occ_at_open} occ_after_open={occ_after_open}"
        );
        ensure!(
            window.is_open() && !window.hidden(),
            "window opened over active process was closed or hidden"
        );
        ensure!(
            !window.occluded(),
            "window opened over active process remained occluded"
        );
        let gpu = Gpu::new()?;
        let out = display::negotiate(
            window.screen_edr(),
            Preferences {
                hdr: false,
                ..Default::default()
            },
        );
        let (w, h) = window.pixels();
        window.configure(&gpu, &display::configuration(&out, w, h)?);
        ensure!(
            matches!(window.acquire()?, window::Acquire::Ready(_)),
            "window opened over active process did not report Acquire::Ready"
        );
        drop(watch);
        window.close();
        drop(window);
        drop(cover);
        if cover_was_active {
            active_watch.wait_next(active_before);
        }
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
        let frontmost = frontmost_app();
        let dev = aion_build::dev().expect("the appkit test builds aion-build with dev");
        let title = aion_build::title(dev, "aion-metal AppKit check");
        let mut window = window::Window::open(&title, 320., 200.)?;
        ensure!(window.is_open(), "window is not open");
        let mtm = MainThreadMarker::new().unwrap();
        let ns = native_window(&title)?;
        let occ_at_open = ns.occlusionState().0;
        let watch = NotificationWatch::occlusion(mtm, &ns);
        if window.occluded() {
            watch.wait_next_pumping(&mut window, watch.count());
        }
        ensure!(!window.occluded(), "window remained occluded after open");
        let occ_after_open = ns.occlusionState().0;
        println!(
            "appkit: frontmost={frontmost} occ_at_open={occ_at_open} occ_after_open={occ_after_open}"
        );
        let before = window::host_time_us();
        translates_posted_events(&mut window)?;
        shows_the_debug_label(&mut window, dev, &title)?;
        ensure!(
            window::host_time_us() >= before,
            "host clock went backwards"
        );
        reports_occlusion(&mut window, &watch, &title)?;
        for hdr in [false, true] {
            presents_a_drawable(&mut window, hdr)?;
        }
        let sender = quits_on_terminate_signals_and_quit_events(&mut window)?;
        drop(watch);
        window.close();
        ensure!(!window.is_open(), "window still open after close");
        let reply = sender.wait_with_output()?;
        let reply = String::from_utf8_lossy(&reply.stdout);
        ensure!(
            reply.trim() == "answered",
            "close answered the quit Apple event with {reply:?}"
        );
        drop(window);
        opens_in_front_of_active_process()?;
        Ok(())
    }

    fn native_window(title: &str) -> Result<Retained<NSWindow>> {
        let app = NSApplication::sharedApplication(MainThreadMarker::new().unwrap());
        app.windows()
            .iter()
            .find(|w| w.title().to_string() == title)
            .ok_or_else(|| anyhow::anyhow!("no window titled {title:?}"))
    }

    fn assert_occluded(window: &window::Window, gpu: &Gpu, how: &str) -> Result<()> {
        ensure!(window.occluded(), "{how}: window was not reported occluded");
        ensure!(
            matches!(window.acquire()?, window::Acquire::Occluded),
            "{how}: window did not report Acquire::Occluded"
        );
        ensure!(gpu.pending() == 0, "{how}: occluded acquire staged GPU work");
        Ok(())
    }

    fn reports_occlusion(
        window: &mut window::Window,
        watch: &NotificationWatch,
        title: &str,
    ) -> Result<()> {
        let gpu = Gpu::new()?;
        let out = display::negotiate(
            window.screen_edr(),
            Preferences {
                hdr: false,
                ..Default::default()
            },
        );
        let (w, h) = window.pixels();
        window.configure(&gpu, &display::configuration(&out, w, h)?);
        ensure!(
            !window.occluded(),
            "window was occluded before occlusion test"
        );
        let ns = native_window(title)?;
        let frame = ns.frame();
        let cover_title = "aion-metal occlusion cover";
        let before_cover = watch.count();
        let mut cover = window::Window::open(
            cover_title,
            frame.size.width + 8.,
            frame.size.height + 8.,
        )?;
        let cover_ns = native_window(cover_title)?;
        cover_ns.setStyleMask(NSWindowStyleMask::Borderless);
        cover_ns.setContentView(None);
        cover_ns.setOpaque(true);
        cover_ns.setFrame_display(
            NSRect::new(
                NSPoint::new(frame.origin.x - 4., frame.origin.y - 4.),
                NSSize::new(frame.size.width + 8., frame.size.height + 8.),
            ),
            true,
        );
        cover_ns.orderWindow_relativeTo(NSWindowOrderingMode::Above, ns.windowNumber());
        watch.wait_next_pumping(window, before_cover);
        ensure!(
            window.is_open() && !window.hidden(),
            "covered window was closed or hidden"
        );
        assert_occluded(window, &gpu, "covered window")?;
        let before_uncover = watch.count();
        cover.close();
        drop(cover);
        watch.wait_next_pumping(window, before_uncover);
        ensure!(
            !window.occluded(),
            "uncovered window remained reported occluded"
        );
        ensure!(
            matches!(window.acquire()?, window::Acquire::Ready(_)),
            "uncovered window did not report Acquire::Ready"
        );
        Ok(())
    }

    fn acquire(window: &window::Window, which: &str) -> Result<window::Drawable> {
        let window::Acquire::Ready(drawable) = window.acquire()? else {
            anyhow::bail!(
                "expected Acquire::Ready for {which} drawable (occluded={})",
                window.occluded()
            );
        };
        Ok(drawable)
    }

    fn presents_a_drawable(window: &mut window::Window, hdr: bool) -> Result<()> {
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
        let drawable = acquire(window, "a")?;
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
        let drawable = acquire(window, "a second")?;
        let mut encoder = gpu.encoder()?;
        pass.draw(&mut encoder, drawable.target(), &scene, None, None)?;
        gpu.submit(encoder)?;
        drawable.present(&gpu)?;
        gpu.wait()
    }

    fn label_fits(
        window: &mut window::Window,
        dev: aion_build::Dev,
        title: &str,
        want: &str,
        size: (f64, f64),
    ) -> Result<window::LabelState> {
        let ns = native_window(title)?;
        ns.setContentSize(NSSize::new(size.0, size.1));
        window.poll(|_| {});
        ensure!(
            window.points() == size,
            "{:?} is not {size:?}",
            window.points()
        );
        let label = window
            .label(dev)
            .ok_or_else(|| anyhow::anyhow!("no label after show_label"))?;
        ensure!(
            label.text.replace('\n', " ") == want
                && label.left >= 8.
                && label.right == 8.
                && label.bottom == 8.
                && label.top >= 0.
                && label.scale == window.scale(),
            "{label:?} in {size:?}"
        );
        Ok(label)
    }

    fn shows_the_debug_label(
        window: &mut window::Window,
        dev: aion_build::Dev,
        title: &str,
    ) -> Result<()> {
        ensure!(title.ends_with(" (debug)"), "{title:?}");
        ensure!(window.label(dev).is_none(), "a label before show_label");
        let gpu = Gpu::new()?;
        let device = aion_metal::device::describe(dev, &gpu);
        window.show_label(dev, &device);
        let want = aion_build::label(dev, &device.line());
        ensure!(
            want.starts_with("Debug build · ") && want.contains(&gpu.info.name),
            "{want:?}"
        );
        label_fits(window, dev, title, &want, (320., 200.))?;
        label_fits(window, dev, title, &want, (480., 300.))?;
        let long =
            |name: &str| Probe::Known(format!("{name} with an unusually long marketing name"));
        let device = Device {
            model: Probe::Known("Mac16,5".to_string()),
            memory: Probe::Known(Memory::Exact(48 << 30)),
            cpu: long("Apple M4 Max"),
            gpu: long("Apple M4 Max GPU"),
        };
        window.show_label(dev, &device);
        let want = aion_build::label(dev, &device.line());
        let narrow = label_fits(window, dev, title, &want, (320., 200.))?;
        let wide = label_fits(window, dev, title, &want, (720., 300.))?;
        ensure!(
            narrow.text.lines().count() > wide.text.lines().count(),
            "{narrow:?} then {wide:?}"
        );
        label_fits(window, dev, title, &want, (480., 300.))?;
        Ok(())
    }
}
