fn main() -> anyhow::Result<()> {
    #[cfg(target_os = "macos")]
    {
        let mut args = std::env::args().skip(1);
        if args.next().as_deref() == Some("--active-cover") {
            let sock = args
                .next()
                .ok_or_else(|| anyhow::anyhow!("missing cover socket path"))?;
            appkit::run_active_cover(&sock)?;
        } else {
            appkit::run()?;
        }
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
    use dispatch2::DispatchQueue;
    use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol};
    use objc2::{
        DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained, sel,
    };
    use objc2_app_kit::{
        NSApplication, NSApplicationDidBecomeActiveNotification,
        NSApplicationDidResignActiveNotification, NSBackingStoreType, NSEvent, NSEventMask,
        NSEventModifierFlags, NSEventType, NSRunningApplication, NSWindow,
        NSWindowDidChangeOcclusionStateNotification, NSWindowOcclusionState, NSWindowOrderingMode,
        NSWindowStyleMask, NSWorkspace, NSWorkspaceApplicationKey,
        NSWorkspaceDidActivateApplicationNotification, NSWorkspaceScreensDidSleepNotification,
        NSWorkspaceSessionDidResignActiveNotification,
    };
    use objc2_core_foundation::{
        CFArray, CFBoolean, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGRect,
    };
    use objc2_core_graphics::{
        CGRectMakeWithDictionaryRepresentation, CGSessionCopyCurrentDictionary,
    };
    use objc2_foundation::{
        NSDate, NSDefaultRunLoopMode, NSNotification, NSNotificationCenter, NSNotificationName,
        NSPoint, NSRect, NSRunLoop, NSSize, NSString,
    };
    use objc2_quartz_core::CATransaction;
    use std::cell::RefCell;
    use std::fs;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::{Path, PathBuf};
    use std::process::{Command, Output, Stdio};
    use std::ptr::NonNull;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::{self, Receiver, TryRecvError};
    use std::thread::{self, JoinHandle};

    const SEND_QUIT: &str = "ObjC.import('Foundation');function run(argv){var target=$.NSAppleEventDescriptor.descriptorWithProcessIdentifier(parseInt(argv[0]));var event=$.NSAppleEventDescriptor.appleEventWithEventClassEventIDTargetDescriptorReturnIDTransactionID(0x61657674,0x71756974,target,-1,0);var error=Ref();var reply=event.sendEventWithOptionsTimeoutError(3,$.NSAppleEventTimeOutNone,error);if(!reply||reply.isNil())return 'no reply';var code=reply.paramDescriptorForKeyword(0x6572726e);return (code&&!code.isNil())?'refused '+code.int32Value:'answered'}";
    const COVER_TITLE: &str = "aion-metal active cover";
    const CONTROL_TITLE: &str = "aion-metal front control";
    const CG_WINDOW_LIST_ON_SCREEN_ABOVE: u32 = 1 << 1;
    const CG_WINDOW_LIST_INCLUDING_WINDOW: u32 = 1 << 3;
    const CG_WINDOW_LIST_EXCLUDE_DESKTOP: u32 = 1 << 4;
    const SENTINEL_POSTED: isize = 0x4149_0001;
    const SENTINEL_TERMINATE: isize = 0x4149_0002;
    const WAKE_EVENT: isize = 0x4149_0004;

    struct ObserverState {
        app: Retained<NSApplication>,
        failure: RefCell<Option<String>>,
        app_key: &'static NSString,
        activate_name: &'static NSNotificationName,
        trusted: Option<Vec<i32>>,
    }

    define_class!(
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "AionWaitObserver"]
        #[ivars = ObserverState]
        struct WaitObserver;

        unsafe impl NSObjectProtocol for WaitObserver {}

        impl WaitObserver {
            #[unsafe(method(wake:))]
            fn wake(&self, _: &AnyObject) {
                self.post_wake();
            }

            #[unsafe(method(workspaceEvent:))]
            fn workspace_event(&self, note: &NSNotification) {
                let name = note.name();
                if &*name == self.ivars().activate_name {
                    let Some(trusted) = &self.ivars().trusted else {
                        return;
                    };
                    let foreign = note
                        .userInfo()
                        .and_then(|info| info.objectForKey(self.ivars().app_key))
                        .and_then(|obj| {
                            let app = obj.downcast_ref::<NSRunningApplication>()?;
                            let pid = running_app_pid(app);
                            if trusted.contains(&pid) {
                                return None;
                            }
                            let label = app
                                .localizedName()
                                .map(|n| n.to_string())
                                .unwrap_or_else(|| "unknown".to_string());
                            Some(format!("{label} (pid={pid})"))
                        });
                    if let Some(who) = foreign {
                        self.record_failure(format!("foreign application activated: {who}"));
                    }
                } else {
                    self.record_failure(format!("workspace notification: {name}"));
                }
            }
        }
    );

    impl WaitObserver {
        fn new(mtm: MainThreadMarker, trusted: Option<&[i32]>) -> Retained<Self> {
            let (app_key, activate_name) = workspace_activation_keys();
            let app = NSApplication::sharedApplication(mtm);
            let this = Self::alloc(mtm).set_ivars(ObserverState {
                app,
                failure: RefCell::new(None),
                app_key,
                activate_name,
                trusted: trusted.map(|pids| {
                    let mut all = vec![std::process::id() as i32];
                    all.extend_from_slice(pids);
                    all
                }),
            });
            unsafe { msg_send![super(this), init] }
        }

        fn post_wake(&self) {
            let event = sentinel_event(WAKE_EVENT);
            self.ivars().app.postEvent_atStart(&event, true);
        }

        fn record_failure(&self, reason: String) {
            let mut slot = self.ivars().failure.borrow_mut();
            if slot.is_none() {
                *slot = Some(reason);
            }
            self.post_wake();
        }

        fn take_failure(&self) -> Option<String> {
            self.ivars().failure.borrow_mut().take()
        }
    }

    fn workspace_activation_keys() -> (&'static NSString, &'static NSNotificationName) {
        unsafe {
            (
                NSWorkspaceApplicationKey,
                NSWorkspaceDidActivateApplicationNotification,
            )
        }
    }

    fn workspace_interrupt_names() -> [&'static NSNotificationName; 3] {
        unsafe {
            [
                NSWorkspaceScreensDidSleepNotification,
                NSWorkspaceSessionDidResignActiveNotification,
                NSWorkspaceDidActivateApplicationNotification,
            ]
        }
    }

    fn app_notification_names() -> (
        &'static NSNotificationName,
        &'static NSNotificationName,
        &'static NSNotificationName,
    ) {
        unsafe {
            (
                NSWindowDidChangeOcclusionStateNotification,
                NSApplicationDidBecomeActiveNotification,
                NSApplicationDidResignActiveNotification,
            )
        }
    }

    fn observe_notification(
        center: &NSNotificationCenter,
        observer: &WaitObserver,
        selector: objc2::runtime::Sel,
        name: &NSNotificationName,
        object: Option<&AnyObject>,
    ) {
        unsafe {
            center.addObserver_selector_name_object(observer, selector, Some(name), object);
        }
    }

    fn unobserve_notification(center: &NSNotificationCenter, observer: &WaitObserver) {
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

    fn peek_application_event(app: &NSApplication) -> Option<Retained<NSEvent>> {
        let past = NSDate::distantPast();
        unsafe {
            app.nextEventMatchingMask_untilDate_inMode_dequeue(
                NSEventMask::ApplicationDefined,
                Some(&past),
                NSDefaultRunLoopMode,
                false,
            )
        }
    }

    fn new_cover_window(mtm: MainThreadMarker, rect: NSRect) -> Retained<NSWindow> {
        unsafe {
            let window = NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                rect,
                NSWindowStyleMask::Borderless,
                NSBackingStoreType::Buffered,
                false,
            );
            window.setReleasedWhenClosed(false);
            window
        }
    }

    fn new_control_window(mtm: MainThreadMarker, rect: NSRect) -> Retained<NSWindow> {
        let style = NSWindowStyleMask::Titled
            | NSWindowStyleMask::Closable
            | NSWindowStyleMask::Miniaturizable
            | NSWindowStyleMask::Resizable;
        unsafe {
            let window = NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                rect,
                style,
                NSBackingStoreType::Buffered,
                false,
            );
            window.setReleasedWhenClosed(false);
            window
        }
    }

    fn cast_cf_dict(dict: CFRetained<CFDictionary>) -> CFRetained<CFDictionary<CFString, CFType>> {
        unsafe { CFRetained::cast_unchecked::<CFDictionary<CFString, CFType>>(dict) }
    }

    fn copy_window_list(
        option: u32,
        relative_to: u32,
    ) -> Option<CFRetained<CFArray<CFDictionary>>> {
        unsafe extern "C" {
            fn CGWindowListCopyWindowInfo(
                option: u32,
                relative_to_window: u32,
            ) -> Option<NonNull<CFArray>>;
        }
        unsafe {
            let raw = CGWindowListCopyWindowInfo(option, relative_to)?;
            let array = CFRetained::from_raw(raw);
            Some(CFRetained::cast_unchecked::<CFArray<CFDictionary>>(array))
        }
    }

    fn bounds_from_dict(dict: &CFDictionary) -> Option<CGRect> {
        let mut rect = CGRect::ZERO;
        let ok = unsafe { CGRectMakeWithDictionaryRepresentation(Some(dict), &mut rect) };
        ok.then_some(rect)
    }

    struct WaitSubscription {
        default_center: Retained<NSNotificationCenter>,
        workspace_center: Retained<NSNotificationCenter>,
        observer: Retained<WaitObserver>,
    }

    impl WaitSubscription {
        fn new(
            mtm: MainThreadMarker,
            window: Option<&NSWindow>,
            app: Option<&NSApplication>,
            trusted: Option<&[i32]>,
        ) -> Self {
            let default_center = NSNotificationCenter::defaultCenter();
            let workspace_center = NSWorkspace::sharedWorkspace().notificationCenter();
            let observer = WaitObserver::new(mtm, trusted);
            let (occlusion_name, become_active_name, resign_active_name) = app_notification_names();
            if let Some(win) = window {
                observe_notification(
                    &default_center,
                    &observer,
                    sel!(wake:),
                    occlusion_name,
                    Some(win),
                );
            }
            if let Some(app_obj) = app {
                observe_notification(
                    &default_center,
                    &observer,
                    sel!(wake:),
                    become_active_name,
                    Some(app_obj),
                );
                observe_notification(
                    &default_center,
                    &observer,
                    sel!(wake:),
                    resign_active_name,
                    Some(app_obj),
                );
            }
            for name in workspace_interrupt_names() {
                observe_notification(
                    &workspace_center,
                    &observer,
                    sel!(workspaceEvent:),
                    name,
                    None,
                );
            }
            Self {
                default_center,
                workspace_center,
                observer,
            }
        }

        fn check_failure(&self, context: &str) -> Result<()> {
            if let Some(reason) = self.observer.take_failure() {
                anyhow::bail!("{context}: {reason}");
            }
            Ok(())
        }
    }

    impl Drop for WaitSubscription {
        fn drop(&mut self) {
            unobserve_notification(&self.default_center, &self.observer);
            unobserve_notification(&self.workspace_center, &self.observer);
        }
    }

    fn ensure_session_active() -> Result<()> {
        let raw = CGSessionCopyCurrentDictionary()
            .ok_or_else(|| anyhow::anyhow!("session precondition failed: no GUI session"))?;
        let dict = cast_cf_dict(raw);
        let on_console_key = CFString::from_static_str("kCGSSessionOnConsoleKey");
        let on_console = dict
            .get(&on_console_key)
            .and_then(|v| v.downcast_ref::<CFBoolean>().map(CFBoolean::as_bool))
            .unwrap_or(false);
        ensure!(
            on_console,
            "session precondition failed: GUI session is not on the console"
        );
        let locked_key = CFString::from_static_str("CGSSessionScreenIsLocked");
        let locked = dict
            .get(&locked_key)
            .and_then(|v| v.downcast_ref::<CFBoolean>().map(CFBoolean::as_bool))
            .unwrap_or(false);
        ensure!(
            !locked,
            "session precondition failed: GUI session screen is locked"
        );
        Ok(())
    }

    #[derive(Debug)]
    struct WindowEntry {
        number: u32,
        pid: i32,
        layer: i32,
        alpha: f64,
        owner: String,
        bounds: CGRect,
    }

    fn cf_dict_i64(dict: &CFDictionary<CFString, CFType>, key: &'static str) -> Option<i64> {
        let key = CFString::from_static_str(key);
        dict.get(&key)
            .and_then(|v| v.downcast_ref::<CFNumber>().and_then(CFNumber::as_i64))
    }

    fn cf_dict_f64(dict: &CFDictionary<CFString, CFType>, key: &'static str) -> Option<f64> {
        let key = CFString::from_static_str(key);
        dict.get(&key)
            .and_then(|v| v.downcast_ref::<CFNumber>().and_then(CFNumber::as_f64))
    }

    fn cf_dict_string(dict: &CFDictionary<CFString, CFType>, key: &'static str) -> Option<String> {
        let key = CFString::from_static_str(key);
        dict.get(&key)
            .and_then(|v| v.downcast_ref::<CFString>().map(ToString::to_string))
    }

    fn query_windows_above(win_id: u32) -> Result<(CGRect, Vec<WindowEntry>)> {
        let option = CG_WINDOW_LIST_ON_SCREEN_ABOVE
            | CG_WINDOW_LIST_INCLUDING_WINDOW
            | CG_WINDOW_LIST_EXCLUDE_DESKTOP;
        let list = copy_window_list(option, win_id)
            .ok_or_else(|| anyhow::anyhow!("CGWindowListCopyWindowInfo returned null"))?;
        let bounds_key = CFString::from_static_str("kCGWindowBounds");
        let mut self_bounds = None;
        let mut above = Vec::new();
        for item in list.iter() {
            let dict = cast_cf_dict(item);
            let Some(number) = cf_dict_i64(&dict, "kCGWindowNumber").map(|n| n as u32) else {
                continue;
            };
            let bounds = dict
                .get(&bounds_key)
                .and_then(|v| v.downcast_ref::<CFDictionary>().and_then(bounds_from_dict))
                .unwrap_or(CGRect::ZERO);
            if number == win_id {
                self_bounds = Some(bounds);
                continue;
            }
            let pid = cf_dict_i64(&dict, "kCGWindowOwnerPID").unwrap_or(-1) as i32;
            let layer = cf_dict_i64(&dict, "kCGWindowLayer").unwrap_or(0) as i32;
            let alpha = cf_dict_f64(&dict, "kCGWindowAlpha").unwrap_or(1.0);
            let owner = cf_dict_string(&dict, "kCGWindowOwnerName")
                .unwrap_or_else(|| "unknown".to_string());
            above.push(WindowEntry {
                number,
                pid,
                layer,
                alpha,
                owner,
                bounds,
            });
        }
        let self_bounds = self_bounds.ok_or_else(|| {
            anyhow::anyhow!("window {win_id} was not present in on-screen CGWindowList")
        })?;
        Ok((self_bounds, above))
    }

    fn flush_window_order(ns: &NSWindow, app: &NSApplication) {
        ns.display();
        CATransaction::flush();
        let _ = peek_application_event(app);
    }

    fn rects_intersect(a: CGRect, b: CGRect) -> bool {
        a.origin.x < b.origin.x + b.size.width
            && b.origin.x < a.origin.x + a.size.width
            && a.origin.y < b.origin.y + b.size.height
            && b.origin.y < a.origin.y + a.size.height
    }

    fn ensure_unobstructed_above(
        win_id: u32,
        ignore_win: Option<u32>,
        context: &str,
    ) -> Result<()> {
        let (self_bounds, above) = query_windows_above(win_id)?;
        for entry in above {
            if entry.alpha <= 0.0 || Some(entry.number) == ignore_win {
                continue;
            }
            if entry.layer == 0 && rects_intersect(self_bounds, entry.bounds) {
                anyhow::bail!(
                    "{context}: window {win_id} is behind {:?} (pid={}, win={}, layer={}, bounds={:?})",
                    entry.owner,
                    entry.pid,
                    entry.number,
                    entry.layer,
                    entry.bounds
                );
            }
        }
        Ok(())
    }

    fn is_window_above(target_win: u32, candidate_above: u32) -> Result<bool> {
        let (self_bounds, above) = query_windows_above(target_win)?;
        Ok(above
            .iter()
            .any(|e| e.number == candidate_above && rects_intersect(self_bounds, e.bounds)))
    }

    fn dequeue_any_event(app: &NSApplication) -> Option<Retained<NSEvent>> {
        let past = NSDate::distantPast();
        unsafe {
            app.nextEventMatchingMask_untilDate_inMode_dequeue(
                NSEventMask::Any,
                Some(&past),
                NSDefaultRunLoopMode,
                true,
            )
        }
    }

    fn drain_app_events(app: &NSApplication) {
        while let Some(event) = dequeue_any_event(app) {
            app.sendEvent(&event);
        }
    }

    fn wait_for_occlusion(
        mtm: MainThreadMarker,
        window: &mut window::Window,
        ns: &NSWindow,
        want_occluded: bool,
        trusted: Option<&[i32]>,
        context: &str,
    ) -> Result<()> {
        let app = NSApplication::sharedApplication(mtm);
        let sub = WaitSubscription::new(mtm, Some(ns), None, trusted);
        loop {
            sub.check_failure(context)?;
            ensure!(
                window.is_open(),
                "{context}: window closed while waiting for occluded={want_occluded}"
            );
            let api_occluded = window.occluded();
            let raw_occluded = !ns
                .occlusionState()
                .contains(NSWindowOcclusionState::Visible);
            ensure!(
                api_occluded == raw_occluded,
                "{context}: Window::occluded() ({api_occluded}) disagreed with occlusionState ({})",
                ns.occlusionState().0
            );
            if api_occluded == want_occluded {
                return Ok(());
            }
            if want_occluded {
                wait_for_app_event(&app);
            } else {
                window.wait_while_occluded();
            }
            window.poll(|_| {});
        }
    }

    fn build_cover_bundle(exe: &Path, bundle_dir: &Path) -> Result<()> {
        if bundle_dir.exists() {
            let _ = fs::remove_dir_all(bundle_dir);
        }
        let macos_dir = bundle_dir.join("Contents").join("MacOS");
        fs::create_dir_all(&macos_dir)?;
        let bin_path = macos_dir.join("aion-metal-cover");
        if fs::hard_link(exe, &bin_path).is_err() {
            fs::copy(exe, &bin_path)?;
        }
        let plist_path = bundle_dir.join("Contents").join("Info.plist");
        let plist = concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
            "<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n",
            "<plist version=\"1.0\">\n",
            "<dict>\n",
            "  <key>CFBundleExecutable</key><string>aion-metal-cover</string>\n",
            "  <key>CFBundleIdentifier</key><string>com.aionios.metal.test.cover</string>\n",
            "  <key>CFBundleName</key><string>aion-metal-cover</string>\n",
            "  <key>CFBundlePackageType</key><string>APPL</string>\n",
            "  <key>CFBundleVersion</key><string>1</string>\n",
            "  <key>NSPrincipalClass</key><string>NSApplication</string>\n",
            "</dict>\n",
            "</plist>\n",
        );
        fs::write(&plist_path, plist)?;
        Ok(())
    }

    struct CoverProcess {
        stream: Option<UnixStream>,
        watcher: Option<JoinHandle<()>>,
        bundle_dir: PathBuf,
        sock_path: PathBuf,
        stderr_path: PathBuf,
        pid: i32,
        win_id: u32,
        active: bool,
        ready: String,
    }

    impl CoverProcess {
        fn spawn() -> Result<Self> {
            let exe = std::env::current_exe()?;
            let id = std::process::id();
            let tmp = std::env::temp_dir();
            let bundle_dir = tmp.join(format!("aion-metal-cover-{id}.app"));
            let sock_path = tmp.join(format!("aion-metal-cover-{id}.sock"));
            let stderr_path = tmp.join(format!("aion-metal-cover-{id}.stderr"));
            if sock_path.exists() {
                let _ = fs::remove_file(&sock_path);
            }
            let mut guard = Self {
                stream: None,
                watcher: None,
                bundle_dir,
                sock_path,
                stderr_path,
                pid: 0,
                win_id: 0,
                active: false,
                ready: String::new(),
            };
            build_cover_bundle(&exe, &guard.bundle_dir)?;
            let listener = UnixListener::bind(&guard.sock_path)?;
            let mut open_child = Command::new("/usr/bin/open")
                .args(["-n", "-W", "--stderr"])
                .arg(&guard.stderr_path)
                .arg(&guard.bundle_dir)
                .args(["--args", "--active-cover"])
                .arg(&guard.sock_path)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::inherit())
                .spawn()?;
            let connected = Arc::new(AtomicBool::new(false));
            let connected_watch = Arc::clone(&connected);
            let sock_watch = guard.sock_path.clone();
            guard.watcher = Some(thread::spawn(move || {
                let status = open_child.wait();
                if !connected_watch.load(Ordering::SeqCst)
                    && let Ok(mut s) = UnixStream::connect(&sock_watch)
                {
                    let _ = writeln!(s, "ERROR open exited before cover connected: {status:?}");
                    let _ = s.flush();
                }
            }));
            let (stream, _) = listener.accept()?;
            connected.store(true, Ordering::SeqCst);
            let mut reader = BufReader::new(stream);
            let mut line = String::new();
            let n = reader.read_line(&mut line)?;
            guard.stream = Some(reader.into_inner());
            ensure!(
                n > 0 && line.starts_with("READY "),
                "active cover helper failed before becoming ready: {line:?}"
            );
            let ready = line.trim().to_string();
            let mut pid = None;
            let mut win_id = None;
            let mut active = None;
            for token in ready.split_whitespace().skip(1) {
                if let Some(v) = token.strip_prefix("pid=") {
                    pid = v.parse::<i32>().ok();
                } else if let Some(v) = token.strip_prefix("win=") {
                    win_id = v.parse::<u32>().ok();
                } else if let Some(v) = token.strip_prefix("active=") {
                    active = v.parse::<bool>().ok();
                }
            }
            guard.pid = pid.ok_or_else(|| anyhow::anyhow!("cover missing pid: {ready:?}"))?;
            guard.win_id =
                win_id.ok_or_else(|| anyhow::anyhow!("cover missing win id: {ready:?}"))?;
            guard.active =
                active.ok_or_else(|| anyhow::anyhow!("cover missing active flag: {ready:?}"))?;
            guard.ready = ready;
            Ok(guard)
        }

        fn ready_line(&self) -> &str {
            &self.ready
        }

        fn pid(&self) -> i32 {
            self.pid
        }

        fn win_id(&self) -> u32 {
            self.win_id
        }

        fn is_active(&self) -> bool {
            self.active
        }
    }

    impl Drop for CoverProcess {
        fn drop(&mut self) {
            self.stream.take();
            if let Some(handle) = self.watcher.take() {
                let _ = handle.join();
            }
            let _ = fs::remove_file(&self.sock_path);
            let _ = fs::remove_file(&self.stderr_path);
            let _ = fs::remove_dir_all(&self.bundle_dir);
        }
    }

    fn frontmost_app() -> String {
        NSWorkspace::sharedWorkspace()
            .frontmostApplication()
            .and_then(|app| app.localizedName().map(|n| n.to_string()))
            .unwrap_or_else(|| "none".to_string())
    }

    fn running_app_pid(app: &NSRunningApplication) -> i32 {
        unsafe { msg_send![app, processIdentifier] }
    }

    fn frontmost_pid() -> Option<i32> {
        NSWorkspace::sharedWorkspace()
            .frontmostApplication()
            .map(|app| running_app_pid(&app))
    }

    pub fn run_active_cover(sock_path: &str) -> Result<()> {
        let mut stream = UnixStream::connect(sock_path)?;
        match run_active_cover_inner(&mut stream) {
            Ok(()) => Ok(()),
            Err(err) => {
                let _ = writeln!(stream, "ERROR {err}");
                let _ = stream.flush();
                Err(err)
            }
        }
    }

    fn run_active_cover_inner(stream: &mut UnixStream) -> Result<()> {
        ensure_session_active()?;
        let mut cover = window::Window::open(COVER_TITLE, 336., 216.)?;
        let mtm = MainThreadMarker::new().unwrap();
        let app = NSApplication::sharedApplication(mtm);
        let cover_ns = native_window(COVER_TITLE)?;
        cover_ns.makeKeyAndOrderFront(None);
        app.activate();
        cover_ns.orderFrontRegardless();
        flush_window_order(&cover_ns, &app);
        let win_id = cover_ns.windowNumber() as u32;
        ensure_unobstructed_above(win_id, None, "active cover")?;
        {
            let sub = WaitSubscription::new(mtm, Some(&cover_ns), Some(&app), Some(&[]));
            while !app.isActive() || cover.occluded() {
                sub.check_failure("active cover")?;
                ensure!(cover.is_open(), "active cover closed before becoming ready");
                let api_occluded = cover.occluded();
                let raw_occluded = !cover_ns
                    .occlusionState()
                    .contains(NSWindowOcclusionState::Visible);
                ensure!(
                    api_occluded == raw_occluded,
                    "active cover: Window::occluded() disagreed with occlusionState"
                );
                wait_for_app_event(&app);
                cover.poll(|_| {});
            }
        }
        ensure!(app.isActive(), "active cover application did not activate");
        ensure!(!cover.occluded(), "active cover window remained occluded");
        writeln!(
            stream,
            "READY pid={} win={} active={} key={} frontmost={}",
            std::process::id(),
            win_id,
            app.isActive(),
            cover_ns.isKeyWindow(),
            frontmost_app()
        )?;
        stream.flush()?;
        let mut shutdown_stream = stream.try_clone()?;
        thread::spawn(move || {
            let mut buf = [0u8; 1];
            let _ = shutdown_stream.read(&mut buf);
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

    fn sentinel_event(tag: isize) -> Retained<NSEvent> {
        NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(
            NSEventType::ApplicationDefined,
            NSPoint::new(0., 0.),
            NSEventModifierFlags(0),
            0.,
            0,
            None,
            0,
            tag,
            0,
        )
        .expect("AppKit builds sentinel events")
    }

    fn has_sentinel(app: &NSApplication, tag: isize) -> bool {
        peek_application_event(app).is_some_and(|e| e.data1() == tag)
    }

    fn drain_until_sentinel(
        app: &NSApplication,
        window: &mut window::Window,
        tag: isize,
        mut on_event: impl FnMut(Timed),
    ) -> Result<()> {
        let sentinel = sentinel_event(tag);
        app.postEvent_atStart(&sentinel, false);
        ensure!(
            has_sentinel(app, tag),
            "sentinel event {tag} did not enter the AppKit event queue"
        );
        while has_sentinel(app, tag) {
            wait_for_app_event(app);
            window.poll(&mut on_event);
        }
        Ok(())
    }

    fn translates_posted_events(window: &mut window::Window) -> Result<()> {
        let app = NSApplication::sharedApplication(MainThreadMarker::new().unwrap());
        window.poll(|_| {});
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
        drain_until_sentinel(&app, window, SENTINEL_POSTED, |e| {
            if !matches!(e.event, WindowEvent::Focus(_)) {
                events.push(e)
            }
        })?;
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

    fn quits_after_sentinel(
        app: &NSApplication,
        window: &mut window::Window,
        tag: isize,
        how: &str,
    ) -> Result<()> {
        let mut quits = 0;
        drain_until_sentinel(app, window, tag, |e| {
            quits += usize::from(e.event == WindowEvent::Quit);
        })?;
        window.poll(|e| quits += usize::from(e.event == WindowEvent::Quit));
        ensure!(quits == 1, "{how} gave {quits} Quit events");
        ensure!(window.is_open(), "{how} closed the window");
        Ok(())
    }

    fn send_quit(pid: &str) -> Result<Receiver<std::io::Result<Output>>> {
        let sender = Command::new("osascript")
            .args(["-l", "JavaScript", "-e", SEND_QUIT, pid])
            .stdout(Stdio::piped())
            .spawn()?;
        let (reply, answer) = mpsc::channel();
        thread::spawn(move || {
            let _ = reply.send(sender.wait_with_output());
            DispatchQueue::main().exec_async(|| {});
        });
        Ok(answer)
    }

    fn quits_from_apple_event(
        window: &mut window::Window,
        answer: &Receiver<std::io::Result<Output>>,
    ) -> Result<()> {
        let mut quits = 0;
        loop {
            window.poll(|e| quits += usize::from(e.event == WindowEvent::Quit));
            if quits > 0 {
                break;
            }
            ensure!(
                window.is_open(),
                "a quit Apple event closed the window before reporting Quit"
            );
            ensure!(
                matches!(answer.try_recv(), Err(TryRecvError::Empty)),
                "the quit Apple event sender exited before Quit arrived"
            );
            pump_run_loop();
        }
        window.poll(|e| quits += usize::from(e.event == WindowEvent::Quit));
        ensure!(quits == 1, "a quit Apple event gave {quits} Quit events");
        ensure!(window.is_open(), "a quit Apple event closed the window");
        Ok(())
    }

    fn quits_on_terminate_and_quit_events(
        window: &mut window::Window,
    ) -> Result<Receiver<std::io::Result<Output>>> {
        let app = NSApplication::sharedApplication(MainThreadMarker::new().unwrap());
        window.poll(|_| {});
        app.terminate(None);
        quits_after_sentinel(&app, window, SENTINEL_TERMINATE, "terminate:")?;
        let pid = std::process::id().to_string();
        let answer = send_quit(&pid)?;
        quits_from_apple_event(window, &answer)?;
        ensure!(
            matches!(answer.try_recv(), Err(TryRecvError::Empty)),
            "the quit Apple event was answered before the window closed"
        );
        Ok(answer)
    }

    fn opens_in_front_of_active_process() -> Result<()> {
        ensure_session_active()?;
        let mtm = MainThreadMarker::new().unwrap();
        let app = NSApplication::sharedApplication(mtm);
        let cover = CoverProcess::spawn()?;
        let cover_ready = cover.ready_line().to_string();
        let cover_pid = cover.pid();
        let cover_win_id = cover.win_id();
        ensure!(
            cover.is_active(),
            "active cover helper did not report active=true: [{cover_ready}]"
        );
        ensure!(
            frontmost_pid() == Some(cover_pid),
            "active cover (pid={cover_pid}) is not frontmost (frontmost={:?}, app={})",
            frontmost_pid(),
            frontmost_app()
        );
        drain_app_events(&app);
        if app.isActive() {
            let sub = WaitSubscription::new(mtm, None, Some(&app), None);
            while app.isActive() {
                sub.check_failure("front check resign active")?;
                wait_for_app_event(&app);
                drain_app_events(&app);
            }
        }
        ensure!(
            !app.isActive(),
            "test process remained active while active cover was frontmost"
        );
        let control = new_control_window(
            mtm,
            NSRect::new(NSPoint::new(0., 0.), NSSize::new(320., 200.)),
        );
        control.setTitle(&NSString::from_str(CONTROL_TITLE));
        control.center();
        control.makeKeyAndOrderFront(None);
        app.activate();
        flush_window_order(&control, &app);
        let control_win_id = control.windowNumber() as u32;
        let cover_above_control = is_window_above(control_win_id, cover_win_id)?;
        control.close();
        drop(control);
        ensure!(
            cover_above_control,
            "control window without orderFrontRegardless was not behind active cover [{cover_ready}] (control_win={control_win_id}, app_active={})",
            app.isActive()
        );
        let title = "aion-metal front check";
        let mut window = window::Window::open(title, 320., 200.)?;
        ensure!(window.is_open(), "front-check window is not open");
        let ns = native_window(title)?;
        flush_window_order(&ns, &app);
        let win_id = ns.windowNumber() as u32;
        let cover_above_window = is_window_above(win_id, cover_win_id)?;
        ensure!(
            !cover_above_window,
            "Window::open landed behind active cover [{cover_ready}] (win={win_id})"
        );
        let window_above_cover = is_window_above(cover_win_id, win_id)?;
        ensure!(
            window_above_cover,
            "Window::open was not ordered above active cover [{cover_ready}] (win={win_id})"
        );
        ensure_unobstructed_above(win_id, None, "front check")?;
        let occ_at_open = ns.occlusionState().0;
        wait_for_occlusion(
            mtm,
            &mut window,
            &ns,
            false,
            Some(&[cover_pid]),
            "front check open",
        )?;
        let occ_after_open = ns.occlusionState().0;
        println!(
            "appkit: front_check cover=[{cover_ready}] control_behind={cover_above_control} win_above_cover={window_above_cover} occ_at_open={occ_at_open} occ_after_open={occ_after_open}"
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
        window.close();
        drop(window);
        drop(cover);
        Ok(())
    }

    pub fn run() -> Result<()> {
        ensure_session_active()?;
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
        let app = NSApplication::sharedApplication(mtm);
        let ns = native_window(&title)?;
        flush_window_order(&ns, &app);
        let win_id = ns.windowNumber() as u32;
        ensure_unobstructed_above(win_id, None, "initial open")?;
        let occ_at_open = ns.occlusionState().0;
        wait_for_occlusion(mtm, &mut window, &ns, false, Some(&[]), "initial open")?;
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
        reports_occlusion(mtm, &mut window, &title)?;
        for hdr in [false, true] {
            presents_a_drawable(&mut window, hdr)?;
        }
        for hdr in [false, true] {
            offscreen_frames_match_the_drawable(&mut window, hdr)?;
        }
        live_presentation(&mut window, &ns, dev)?;
        let answer = quits_on_terminate_and_quit_events(&mut window)?;
        window.close();
        ensure!(!window.is_open(), "window still open after close");
        let reply = answer.recv()??;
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

    fn quits_on_a_signal_while_covered(window: &mut window::Window) -> Result<()> {
        window.poll(|_| {});
        let pid = std::process::id().to_string();
        let kill = Command::new("kill").args(["-TERM", &pid]).status()?;
        ensure!(kill.success(), "kill -TERM failed");
        let mut quits = 0;
        while quits == 0 {
            ensure!(
                window.occluded(),
                "the window was uncovered before SIGTERM gave Quit"
            );
            window.wait_while_occluded();
            window.poll(|e| quits += usize::from(e.event == WindowEvent::Quit));
        }
        window.poll(|e| quits += usize::from(e.event == WindowEvent::Quit));
        ensure!(quits == 1, "SIGTERM gave {quits} Quit events");
        ensure!(window.is_open(), "SIGTERM closed the window");
        Ok(())
    }

    fn assert_occluded(window: &window::Window, gpu: &Gpu, how: &str) -> Result<()> {
        ensure!(window.occluded(), "{how}: window was not reported occluded");
        ensure!(
            matches!(window.acquire()?, window::Acquire::Occluded),
            "{how}: window did not report Acquire::Occluded"
        );
        ensure!(
            gpu.pending() == 0,
            "{how}: occluded acquire staged GPU work"
        );
        Ok(())
    }

    fn reports_occlusion(
        mtm: MainThreadMarker,
        window: &mut window::Window,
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
        let win_id = ns.windowNumber() as u32;
        let frame = ns.frame();
        let cover_rect = NSRect::new(
            NSPoint::new(frame.origin.x - 4., frame.origin.y - 4.),
            NSSize::new(frame.size.width + 8., frame.size.height + 8.),
        );
        let cover_ns = new_cover_window(mtm, cover_rect);
        cover_ns.setOpaque(true);
        let cover_win_id = cover_ns.windowNumber() as u32;
        cover_ns.orderWindow_relativeTo(NSWindowOrderingMode::Above, ns.windowNumber());
        wait_for_occlusion(mtm, window, &ns, true, None, "occlusion cover")?;
        ensure!(
            window.is_open() && !window.hidden(),
            "covered window was closed or hidden"
        );
        assert_occluded(window, &gpu, "covered window")?;
        quits_on_a_signal_while_covered(window)?;
        cover_ns.close();
        drop(cover_ns);
        ensure_unobstructed_above(win_id, Some(cover_win_id), "occlusion uncover")?;
        wait_for_occlusion(mtm, window, &ns, false, Some(&[]), "occlusion uncover")?;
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

    fn offscreen_frames_match_the_drawable(window: &mut window::Window, hdr: bool) -> Result<()> {
        const LIGHT: [u16; 8] = [
            0x0000, 0x2e66, 0x3800, 0x3c00, 0x4000, 0x4400, 0x7e00, 0xbc00,
        ];
        let gpu = Gpu::new()?;
        let dev = aion_build::dev().expect("the appkit test builds aion-build with dev");
        let offscreen = window::Window::offscreen(dev, 320., 200.)?;
        let prefs = Preferences {
            hdr,
            ..Default::default()
        };
        let out = display::negotiate(offscreen.screen_edr(), prefs);
        ensure!(
            (out.signal == Signal::Edr) == hdr,
            "the offscreen screen negotiated {out:?}"
        );
        let (w, h) = window.pixels();
        let config = display::configuration(&out, w, h)?;
        window.configure(&gpu, &config);
        offscreen.configure(&gpu, &config);
        let (layer, frame) = (window.layer_state(), offscreen.layer_state());
        ensure!(
            (layer.wants_edr, layer.pixel_format, &layer.colorspace)
                == (frame.wants_edr, frame.pixel_format, &frame.colorspace),
            "the offscreen frame carries {frame:?}, the layer {layer:?}"
        );
        let scene = gpu.texture(TextureDesc {
            width: w,
            height: h,
            format: Format::Rgba16Float,
            mips: 1,
            samples: 1,
        })?;
        let light: Vec<u8> = (0..w as usize * h as usize * 4)
            .flat_map(|i| LIGHT[(i * 7 / 4 + i / 13) % LIGHT.len()].to_le_bytes())
            .collect();
        gpu.write_texture(&scene, 0, &light)?;
        let pass = PresentPass::new(&gpu, &out)?;
        let mut frames = Vec::new();
        for (target, which) in [(&*window, "windowed"), (&offscreen, "offscreen")] {
            let drawable = acquire(target, which)?;
            let mut encoder = gpu.encoder()?;
            pass.draw(&mut encoder, drawable.target(), &scene, None, None)?;
            let len = w as usize * h as usize * out.format.bytes_per_pixel() as usize;
            let mut host = gpu.host(len)?;
            let readback = encoder.read_texture(drawable.target(), &mut host)?;
            gpu.submit(encoder)?;
            frames.push(readback.bytes()?.to_vec());
            drawable.present(&gpu)?;
        }
        let differ = frames[0]
            .iter()
            .zip(&frames[1])
            .filter(|(a, b)| a != b)
            .count();
        ensure!(
            frames[0].len() == frames[1].len() && differ == 0,
            "{:?}: the offscreen frame differs from the drawable in {differ} of {} bytes",
            out.signal,
            frames[0].len()
        );
        println!(
            "appkit: {:?} offscreen frame matches the drawable in all {} bytes",
            out.signal,
            frames[0].len()
        );
        Ok(())
    }

    fn live_presentation(
        window: &mut window::Window,
        ns: &NSWindow,
        dev: aion_build::Dev,
    ) -> Result<()> {
        use aion_present::display::{Display, DrawOutcome, Path, VSync};
        let gpu = std::rc::Rc::new(Gpu::new()?);
        let output = display::negotiate(window.screen_edr(), Preferences::default());
        let (w, h) = window.pixels();
        window.configure(&gpu, &display::configuration(&output, w, h)?);
        ensure!(window.layer_state().display_sync == Some(false));
        let held = (0..3)
            .map(|_| acquire(window, "capacity"))
            .collect::<Result<Vec<_>>>()?;
        let mut player = window.player("test/session-only", &gpu)?;
        ensure!(player.warning().is_some());
        ensure!(window.acquire().is_err());
        ensure!(
            player.draw_if_ready(|_| anyhow::bail!("all drawables held"))? == DrawOutcome::Deferred
        );
        ensure!(
            !player.ready(),
            "a pending drawable request made the player ready before acquisition"
        );
        let app = NSApplication::sharedApplication(MainThreadMarker::new().unwrap());
        app.postEvent_atStart(
            &key(NSEventType::KeyDown, flags::COMMAND, 10., "q", 0x0C),
            false,
        );
        let mut quit = false;
        drain_until_sentinel(&app, window, SENTINEL_POSTED, |event| {
            quit |= event.event == WindowEvent::Quit
        })?;
        ensure!(quit, "blocked drawable acquisition delayed quit");
        drop(held);
        for (toggle, requested) in [
            (false, VSync::Off),
            (true, VSync::On),
            (false, VSync::On),
            (true, VSync::Off),
        ] {
            if toggle {
                app.postEvent_atStart(&key(NSEventType::KeyDown, 0, 11., "", 0x64), false);
                drain_until_sentinel(&app, window, SENTINEL_POSTED, |event| {
                    assert!(!matches!(
                        event.event,
                        WindowEvent::Key { key: Key::F8, .. }
                    ));
                })?;
            }
            for _ in 0..10 {
                player.request_redraw();
            }
            loop {
                window.poll(|_| {});
                if player.draw_if_ready(|frame| {
                    ensure!((frame.width(), frame.height()) == window.pixels());
                    Ok(())
                })? == DrawOutcome::Submitted
                {
                    break;
                }
                player.wait()?;
            }
            let active = player.status().active.as_ref().unwrap();
            ensure!(player.status().requested == requested && !player.status().pending);
            ensure!(window.layer_state().display_sync == Some(requested.enabled()));
            ensure!(
                (active.path == Path::DisplayLink)
                    == (requested.enabled() && objc2::available!(macos = 14.0))
            );
            ensure!(
                player.draw_if_ready(|_| anyhow::bail!("duplicate opportunity"))?
                    == DrawOutcome::Idle
            );
            let waker = player.waker();
            let woke = std::thread::spawn(move || waker.wake());
            player.wait()?;
            woke.join().unwrap();
            ensure!(!player.ready(), "a wake requested another frame");
            ensure!(
                player.draw_if_ready(|_| anyhow::bail!("wake submitted an idle frame"))?
                    == DrawOutcome::Idle
            );
            player.request_redraw();
            while !player.ready() {
                window.poll(|_| {});
                player.wait()?;
            }
            ensure!(player.draw_if_ready(|_| Ok(()))? == DrawOutcome::Submitted);
            if toggle && requested.enabled() {
                window.display_changed();
                ns.setContentSize(NSSize::new(363., 209.));
                window.poll(|_| {});
                ensure!(window.display_changed() && !window.display_changed());
                let (width, height) = window.pixels();
                window.configure(&gpu, &display::configuration(&output, width, height)?);
                ensure!(window.layer_state().display_sync == Some(true));
            }
        }
        while player.report(dev).unwrap().last_feedback.is_none() {
            window.poll(|_| {});
            player.request_redraw();
            if player.draw_if_ready(|_| Ok(()))? == DrawOutcome::Deferred {
                player.wait()?;
            }
        }
        let report = player.report(dev).unwrap();
        ensure!(report.presented + report.discarded <= report.submitted);
        ensure!(report.last_feedback.unwrap().ordered(None));
        Ok(())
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
