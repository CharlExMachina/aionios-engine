//! A minimal AppKit host: one window whose content view is backed by a
//! `CAMetalLayer`. The game owns the loop and pumps events each frame, so no
//! callback can re-enter rendering. Key events are consumed here (forwarding
//! them would make AppKit beep for unhandled keys); everything else is sent
//! on to the application for window management.
use anyhow::{Result, ensure};
use objc2::{MainThreadMarker, MainThreadOnly, rc::Retained};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSEvent, NSEventMask,
    NSEventModifierFlags, NSEventType, NSScreen, NSView, NSWindow, NSWindowStyleMask,
};
use objc2_foundation::{NSDate, NSDefaultRunLoopMode, NSPoint, NSRect, NSSize, NSString};
use objc2_quartz_core::CAMetalLayer;

use crate::{keycode, modifiers::Modifiers};
use aion_present::event::WindowEvent;

/// The AppKit event as this host has always delivered it. Use
/// [`Window::poll_portable`] for the API-neutral [`WindowEvent`] with
/// physical [`aion_present::Key`] codes, including per-side modifiers.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// `code` is the macOS virtual key code; `text` the produced characters.
    Key {
        code: u16,
        down: bool,
        repeat: bool,
        text: String,
    },
    /// Pointer position in view points, origin at the top left.
    Pointer { x: f64, y: f64, phase: Phase },
    /// On loss, the host should cancel active actions before accepting new input.
    Focus(bool),
    /// Command-Q or the close button.
    Quit,
}
/// Pointer phase. The same type as [`aion_present::PointerPhase`].
pub use aion_present::event::PointerPhase as Phase;

/// The event's own AppKit time in microseconds since system startup
/// ([`aion_present::TimeDomain::MachAbsolute`], the clock read by
/// [`host_time_us`]). Focus and window transitions use their observation
/// time. Bindings use this only to order local input, never as simulation
/// state. The same generic record as [`aion_present::Timed`].
pub type Timed = aion_present::event::Timed<Event>;

/// Now, in the time domain of [`Timed::at_us`]: `NSProcessInfo` system
/// uptime in microseconds.
pub fn host_time_us() -> u64 {
    (objc2_foundation::NSProcessInfo::processInfo().systemUptime() * 1e6).round() as u64
}

impl Event {
    /// The API-neutral event. Key codes are mapped with [`keycode::key`];
    /// unknown codes become [`aion_present::Key::Unidentified`] and keep the
    /// native code for diagnostics.
    ///
    /// An `Event` from [`Window::poll`] or [`Window::poll_timed`] has
    /// already lost modifier detail: both Shift keys arrive as one merged
    /// modifier under code 56 (so right Shift converts to `ShiftLeft`, and
    /// with both held only the first press and last release appear), and
    /// Control, Option and Command changes are not reported at all. Use
    /// [`Window::poll_portable`], which translates modifier events before
    /// that merge.
    ///
    /// Keys are mapped with the ANSI table: on ISO keyboards the keys
    /// reported as 0x0A and 0x32 come out swapped (see
    /// [`keycode::key_on`]).
    pub fn portable(&self) -> WindowEvent {
        match self {
            Self::Key {
                code,
                down,
                repeat,
                text,
            } => WindowEvent::Key {
                key: keycode::key(*code).unwrap_or(aion_present::Key::Unidentified),
                native: u32::from(*code),
                down: *down,
                repeat: *repeat,
                text: text.clone(),
            },
            Self::Pointer { x, y, phase } => WindowEvent::Pointer {
                x: *x,
                y: *y,
                phase: *phase,
            },
            Self::Focus(f) => WindowEvent::Focus(*f),
            Self::Quit => WindowEvent::Quit,
        }
    }
}

pub struct Window {
    app: Retained<NSApplication>,
    window: Retained<NSWindow>,
    view: Retained<NSView>,
    layer: Retained<CAMetalLayer>,
    open: bool,
    focused: bool,
    modifiers: Modifiers,
}

/// One translated AppKit event, routed to the legacy stream, the portable
/// stream or both.
enum Item {
    Both(Event),
    Legacy(Event),
    Portable(WindowEvent),
}

/// What the `CAMetalLayer` carries after the surface was configured.
#[derive(Clone, Debug, Default)]
pub struct LayerState {
    pub wants_edr: bool,
    /// Raw `MTLPixelFormat` (115 = RGBA16Float, 80 = BGRA8Unorm).
    pub pixel_format: u64,
    pub colorspace: Option<String>,
    pub contents_scale: f64,
}

/// EDR state of a screen as AppKit reports it, independent of wgpu.
#[derive(Clone, Copy, Debug, Default)]
pub struct ScreenEdr {
    pub current: f64,
    pub potential: f64,
    pub reference: f64,
}

impl Window {
    /// Create the application (regular activation policy), the window and its
    /// layer. Must run on the main thread.
    pub fn open(title: &str, width: f64, height: f64) -> Result<Self> {
        let mtm = MainThreadMarker::new()
            .ok_or_else(|| anyhow::anyhow!("AppKit requires the main thread"))?;
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
        app.finishLaunching();
        let rect = NSRect::new(NSPoint::new(0., 0.), NSSize::new(width, height));
        let style = NSWindowStyleMask::Titled
            | NSWindowStyleMask::Closable
            | NSWindowStyleMask::Miniaturizable
            | NSWindowStyleMask::Resizable;
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                rect,
                style,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        unsafe { window.setReleasedWhenClosed(false) };
        window.setTitle(&NSString::from_str(title));
        let view = NSView::initWithFrame(NSView::alloc(mtm), rect);
        let layer = CAMetalLayer::new();
        layer.setContentsScale(window.backingScaleFactor());
        view.setWantsLayer(true);
        view.setLayer(Some(&layer));
        // The view must be the layer's delegate: wgpu (and AppKit EDR
        // bookkeeping) resolve the hosting window and screen through it.
        unsafe {
            let _: () = objc2::msg_send![&*layer, setDelegate: &*view];
        }
        window.setContentView(Some(&view));
        window.setAcceptsMouseMovedEvents(true);
        window.center();
        window.makeKeyAndOrderFront(None);
        app.activate();
        ensure!(window.isVisible(), "window failed to open");
        Ok(Self {
            app,
            window,
            view,
            layer,
            open: true,
            focused: false,
            modifiers: Modifiers::default(),
        })
    }

    /// Raw `CAMetalLayer*` for `wgpu::SurfaceTargetUnsafe::CoreAnimationLayer`.
    pub fn layer_ptr(&self) -> *mut std::ffi::c_void {
        Retained::as_ptr(&self.layer) as *mut _
    }

    pub fn layer(&self) -> &CAMetalLayer {
        &self.layer
    }

    pub fn scale(&self) -> f64 {
        self.window.backingScaleFactor()
    }

    /// Content size in points.
    pub fn points(&self) -> (f64, f64) {
        let b = self.view.bounds();
        (b.size.width, b.size.height)
    }

    /// Drawable size in pixels. Keeps the layer's contents scale in step with
    /// the backing store when the window moves between screens.
    pub fn pixels(&self) -> (u32, u32) {
        let s = self.scale();
        if (self.layer.contentsScale() - s).abs() > 1e-9 {
            self.layer.setContentsScale(s);
        }
        let (w, h) = self.points();
        (
            (w * s).round().max(1.) as u32,
            (h * s).round().max(1.) as u32,
        )
    }

    pub fn layer_state(&self) -> LayerState {
        let colorspace = self
            .layer
            .colorspace()
            .and_then(|c| objc2_core_graphics::CGColorSpace::name(Some(&c)))
            .map(|s| s.to_string());
        LayerState {
            wants_edr: self.layer.wantsExtendedDynamicRangeContent(),
            pixel_format: self.layer.pixelFormat().0 as u64,
            colorspace,
            contents_scale: self.layer.contentsScale(),
        }
    }

    pub fn set_title(&self, title: &str) {
        self.window.setTitle(&NSString::from_str(title));
    }

    pub fn is_open(&self) -> bool {
        self.open && (self.window.isVisible() || self.hidden())
    }

    pub fn hidden(&self) -> bool {
        self.window.isMiniaturized() || self.app.isHidden()
    }

    pub fn focused(&self) -> bool {
        self.open && self.app.isActive() && self.window.isKeyWindow() && !self.hidden()
    }

    fn focus_change(&mut self, emit: &mut impl FnMut(u64, Item)) {
        let focused = self.focused();
        if focused != self.focused {
            self.focused = focused;
            if !focused {
                self.modifiers.clear();
            }
            emit(Self::uptime_us(), Item::Both(Event::Focus(focused)));
        }
    }

    pub fn screen_edr(&self) -> Option<ScreenEdr> {
        let screen: Retained<NSScreen> = self.window.screen()?;
        Some(ScreenEdr {
            current: screen.maximumExtendedDynamicRangeColorComponentValue(),
            potential: screen.maximumPotentialExtendedDynamicRangeColorComponentValue(),
            reference: screen.maximumReferenceExtendedDynamicRangeColorComponentValue(),
        })
    }

    /// Drain pending AppKit events without blocking.
    pub fn poll(&mut self) -> Vec<Event> {
        let mut events = Vec::new();
        self.poll_timed(|ev| events.push(ev.event));
        events
    }

    /// Same as [`host_time_us`].
    pub fn uptime_us() -> u64 {
        host_time_us()
    }

    /// Drain events as API-neutral [`WindowEvent`]s with the same
    /// timestamps as [`Window::poll_timed`]. Modifier keys are translated
    /// from each `flagsChanged` event before Shift is merged, so every
    /// physical Shift, Control, Option and Command key reports its own
    /// press and release ([`crate::modifiers`]); held modifiers are
    /// forgotten on focus loss. Other events match [`Event::portable`].
    ///
    /// Both drain methods share one modifier state, so a host may switch
    /// between them.
    pub fn poll_portable(&mut self, mut emit: impl FnMut(aion_present::Timed)) {
        objc2::rc::autoreleasepool(|_| {
            self.poll_once(&mut |at_us, item| {
                let event = match item {
                    Item::Both(e) => e.portable(),
                    Item::Portable(e) => e,
                    Item::Legacy(_) => return,
                };
                emit(aion_present::Timed { event, at_us })
            })
        });
    }

    /// Drain events without allocating a second vector. A host should
    /// handle unexpected clock skew before inserting into its input queue.
    pub fn poll_timed(&mut self, mut emit: impl FnMut(Timed)) {
        objc2::rc::autoreleasepool(|_| {
            self.poll_once(&mut |at_us, item| match item {
                Item::Both(event) | Item::Legacy(event) => emit(Timed { event, at_us }),
                Item::Portable(_) => {}
            })
        });
    }

    fn poll_once(&mut self, emit: &mut impl FnMut(u64, Item)) {
        self.focus_change(emit);
        loop {
            let event: Option<Retained<NSEvent>> = unsafe {
                self.app.nextEventMatchingMask_untilDate_inMode_dequeue(
                    NSEventMask::Any,
                    Some(&NSDate::distantPast()),
                    NSDefaultRunLoopMode,
                    true,
                )
            };
            let Some(event) = event else { break };
            let kind = event.r#type();
            let at_us = (event.timestamp() * 1e6).round() as u64;
            let mut send = |item| emit(at_us, item);
            match kind {
                NSEventType::FlagsChanged => {
                    let flags = event.modifierFlags().0 as u64;
                    // Legacy: both shift keys form a single logical
                    // modifier. Its up edge follows the last lift,
                    // independent of side.
                    if let Some(down) = self.modifiers.legacy_shift(flags) {
                        send(Item::Legacy(Event::Key {
                            code: 56,
                            down,
                            repeat: false,
                            text: String::new(),
                        }));
                    }
                    // Portable: one edge per physical key.
                    self.modifiers
                        .flags_changed(event.keyCode(), flags, |e| send(Item::Portable(e.event())));
                }
                NSEventType::KeyDown | NSEventType::KeyUp => {
                    let down = kind == NSEventType::KeyDown;
                    let text = event
                        .charactersIgnoringModifiers()
                        .map(|s| s.to_string())
                        .unwrap_or_default();
                    let command = event
                        .modifierFlags()
                        .contains(NSEventModifierFlags::Command);
                    if command && down && (text == "q" || text == "w") {
                        send(Item::Both(Event::Quit));
                    } else {
                        // TODO(iso): on ISO keyboards AppKit reports the
                        // keys at 0x0A and 0x32 swapped. Normalising needs
                        // the hardware layout (Carbon `KBGetLayoutType(
                        // LMGetKbdType())`), which objc2 does not bind;
                        // until a reviewed FFI binding exists the ANSI
                        // table is used. See `keycode::key_on`.
                        send(Item::Both(Event::Key {
                            code: event.keyCode(),
                            down,
                            repeat: down && event.isARepeat(),
                            text,
                        }));
                    }
                    continue;
                }
                NSEventType::LeftMouseDown
                | NSEventType::LeftMouseDragged
                | NSEventType::LeftMouseUp => {
                    let p = event.locationInWindow();
                    let (_, h) = self.points();
                    let phase = match kind {
                        NSEventType::LeftMouseDown => Phase::Down,
                        NSEventType::LeftMouseUp => Phase::Up,
                        _ => Phase::Drag,
                    };
                    send(Item::Both(Event::Pointer {
                        x: p.x,
                        y: h - p.y,
                        phase,
                    }));
                }
                _ => {}
            }
            self.app.sendEvent(&event);
            self.focus_change(emit);
        }
        self.focus_change(emit);
        if self.open && !self.is_open() {
            self.open = false;
            emit(Self::uptime_us(), Item::Both(Event::Quit));
        }
    }

    pub fn close(&mut self) {
        if self.open {
            self.window.close();
            self.open = false;
        }
        // Let AppKit process the close before the process exits.
        let _ = self.poll();
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        self.close();
    }
}
