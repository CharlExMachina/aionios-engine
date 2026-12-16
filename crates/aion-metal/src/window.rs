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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Down,
    Drag,
    Up,
}

pub struct Window {
    app: Retained<NSApplication>,
    window: Retained<NSWindow>,
    view: Retained<NSView>,
    layer: Retained<CAMetalLayer>,
    open: bool,
    focused: bool,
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

    fn focus_change(&mut self, out: &mut Vec<Event>) {
        let focused = self.focused();
        if focused != self.focused {
            self.focused = focused;
            out.push(Event::Focus(focused));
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
        // The host runs its own loop instead of NSApplication.run. Drain
        // transient event objects even when the player stays open for hours.
        objc2::rc::autoreleasepool(|_| self.poll_once())
    }

    fn poll_once(&mut self) -> Vec<Event> {
        let mut out = Vec::new();
        self.focus_change(&mut out);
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
            match kind {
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
                        out.push(Event::Quit);
                    } else {
                        out.push(Event::Key {
                            code: event.keyCode(),
                            down,
                            repeat: down && event.isARepeat(),
                            text,
                        });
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
                    out.push(Event::Pointer {
                        x: p.x,
                        y: h - p.y,
                        phase,
                    });
                }
                _ => {}
            }
            self.app.sendEvent(&event);
            self.focus_change(&mut out);
        }
        self.focus_change(&mut out);
        if self.open && !self.is_open() {
            self.open = false;
            out.push(Event::Quit);
        }
        out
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
