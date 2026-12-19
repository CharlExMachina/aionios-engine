use super::super::*;
use aion_present::display::{TOGGLE_KEY, VSync};
use objc2_app_kit::NSWindowDelegate;
use objc2_foundation::NSNotification;

#[derive(Default)]
pub(in crate::window) struct State {
    revision: Cell<u64>,
    changed: Cell<bool>,
    current: Cell<Option<VSync>>,
    toggle: Cell<bool>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "AionWindowEvents"]
    #[ivars = State]
    pub(in crate::window) struct ViewEvents;

    unsafe impl NSObjectProtocol for ViewEvents {}

    unsafe impl NSWindowDelegate for ViewEvents {
        #[unsafe(method(windowDidChangeScreen:))]
        fn screen(&self, _: &NSNotification) {
            self.changed();
        }

        #[unsafe(method(windowDidChangeBackingProperties:))]
        fn backing(&self, _: &NSNotification) {
            self.changed();
        }

        #[unsafe(method(windowDidResize:))]
        fn resize(&self, _: &NSNotification) {
            self.changed();
        }

        #[unsafe(method(windowDidEnterFullScreen:))]
        fn full(&self, _: &NSNotification) {
            self.changed();
        }

        #[unsafe(method(windowDidExitFullScreen:))]
        fn windowed(&self, _: &NSNotification) {
            self.changed();
        }

        #[unsafe(method(windowDidChangeOcclusionState:))]
        fn occlusion(&self, _: &NSNotification) {
            self.invalidate();
        }
    }
);

impl ViewEvents {
    pub(in crate::window) fn install(mtm: MainThreadMarker, window: &NSWindow) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(State::default());
        let events: Retained<Self> = unsafe { msg_send![super(this), init] };
        window.setDelegate(Some(ProtocolObject::from_ref(&*events)));
        events
    }

    fn changed(&self) {
        self.ivars().changed.set(true);
        self.invalidate();
    }

    pub(in crate::window) fn invalidate(&self) {
        self.ivars().revision.set(self.revision().wrapping_add(1));
    }

    pub(super) fn revision(&self) -> u64 {
        self.ivars().revision.get()
    }

    pub(in crate::window) fn attached(&self) -> bool {
        self.ivars().current.get().is_some()
    }

    pub(in crate::window) fn sync_enabled(&self) -> bool {
        self.ivars().current.get().is_some_and(VSync::enabled)
    }

    pub(super) fn set(&self, value: Option<VSync>) {
        self.ivars().current.set(value);
        self.ivars().toggle.set(false);
    }

    pub(in crate::window) fn control(&self, key: Key, down: bool, repeat: bool) -> bool {
        if key != TOGGLE_KEY || !self.attached() {
            return false;
        }
        if down && !repeat {
            self.ivars().toggle.set(!self.ivars().toggle.get());
        }
        true
    }

    pub(super) fn toggled(&self) -> bool {
        self.ivars().toggle.take()
    }
}

impl Window {
    pub fn display_changed(&self) -> bool {
        match &*self.0 {
            Host::Screen(s) => s.view_events.ivars().changed.take(),
            Host::Offscreen(_) => false,
        }
    }
}
