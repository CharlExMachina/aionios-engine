fn main() {
    #[cfg(target_os = "macos")]
    alert::run();
}

#[cfg(target_os = "macos")]
mod alert {
    use aion_metal::{FatalRecord, fatal_alert};
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSAlertStyle;
    use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType};
    use std::path::Path;
    use std::ptr::NonNull;

    const EVERY_WINDOW: u32 = 0;
    const HOME: &str = "/Users/p";
    const KEPT: &str = "/Users/p/Library/Logs/Die/run-2026-12-18T180116Z-4821.log";
    const SHOWN: &str = "~/Library/Logs/Die/run-2026-12-18T180116Z-4821.log";
    const LOG: &str = "aionios-fatal 1\napp: Die\n\nError: could not load assets/missing.png\n\nCaused by:\n    No such file or directory (os error 2)\nended: exit 1\n";

    fn copy_window_list() -> CFRetained<CFArray<CFDictionary<CFString, CFType>>> {
        #[link(name = "CoreGraphics", kind = "framework")]
        unsafe extern "C" {
            fn CGWindowListCopyWindowInfo(
                option: u32,
                relative_to_window: u32,
            ) -> Option<NonNull<CFArray>>;
        }
        unsafe {
            let raw = CGWindowListCopyWindowInfo(EVERY_WINDOW, 0)
                .expect("the window server lists every window");
            CFRetained::cast_unchecked(CFRetained::from_raw(raw))
        }
    }

    fn windows_of(pid: u32) -> usize {
        let owner = CFString::from_static_str("kCGWindowOwnerPID");
        copy_window_list()
            .iter()
            .filter(|w| {
                w.get(&owner)
                    .and_then(|v| v.downcast_ref::<CFNumber>().and_then(CFNumber::as_i64))
                    == Some(i64::from(pid))
            })
            .count()
    }

    fn buttons(alert: &objc2_app_kit::NSAlert) -> Vec<String> {
        alert
            .buttons()
            .to_vec()
            .iter()
            .map(|button| button.title().to_string())
            .collect()
    }

    pub fn run() {
        let mtm =
            MainThreadMarker::new().expect("a test without the harness runs on the main thread");
        let dev = aion_build::dev().expect("aion-metal tests build aion-build with dev");
        let pid = std::process::id();
        let kept = FatalRecord::Saved {
            home: Some(Path::new(HOME)),
            path: Path::new(KEPT),
        };
        assert_eq!(windows_of(pid), 0, "windows before any alert");
        for status in [0, libc::SIGKILL, libc::SIGTERM] {
            assert!(
                fatal_alert(dev, mtm, "Die", status, LOG, kept).is_none(),
                "status {status} needs no alert"
            );
        }
        let alert = fatal_alert(dev, mtm, "Die", 1 << 8, LOG, kept).expect("exit 1 alerts");
        assert_eq!(
            (
                alert.messageText().to_string(),
                alert.informativeText().to_string(),
                buttons(&alert),
                alert.alertStyle(),
            ),
            (
                "Die stopped because of an error".to_string(),
                format!("could not load assets/missing.png\n\nThe log is at {SHOWN}."),
                vec!["Close".to_string(), "Show Log".to_string()],
                NSAlertStyle::Critical,
            )
        );
        let panic = fatal_alert(dev, mtm, "Die", 101 << 8, LOG, kept).expect("exit 101 alerts");
        assert_eq!(
            panic.informativeText().to_string(),
            format!("An internal error stopped the game.\n\nThe log is at {SHOWN}.")
        );
        let unsaved = fatal_alert(dev, mtm, "Die", 1 << 8, LOG, FatalRecord::Unsaved)
            .expect("an unsaved log alerts");
        assert_eq!(
            (
                unsaved.informativeText().to_string(),
                buttons(&unsaved),
                unsaved.alertStyle(),
            ),
            (
                "could not load assets/missing.png\n\nThe log could not be saved.".to_string(),
                vec!["Close".to_string()],
                NSAlertStyle::Critical,
            )
        );
        let launcher = fatal_alert(dev, mtm, "Die", 1 << 8, "", FatalRecord::Launcher)
            .expect("a launcher's game alerts");
        assert_eq!(
            (
                launcher.informativeText().to_string(),
                buttons(&launcher),
                launcher.alertStyle(),
            ),
            (
                "An internal error stopped the game.\n\nThe details are in the launcher's log."
                    .to_string(),
                vec!["Close".to_string()],
                NSAlertStyle::Critical,
            )
        );
        assert_eq!(windows_of(pid), 0, "building an alert opens no window");
        println!("alert: built and inspected, never run, no window");
    }
}
