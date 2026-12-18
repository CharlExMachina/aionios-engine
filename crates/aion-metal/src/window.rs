use aion_present::{Key, PointerPhase, Timed, WindowEvent};
use anyhow::{Result, ensure};
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained, sel,
};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate,
    NSApplicationTerminateReply, NSBackingStoreType, NSEvent, NSEventMask, NSEventModifierFlags,
    NSEventType, NSScreen, NSView, NSWindow, NSWindowOcclusionState, NSWindowStyleMask,
};
use objc2_core_foundation::{CFRetained, CFString, CGSize};
use objc2_foundation::{
    NSAppleEventManager, NSAppleEventManagerSuspensionID, NSDate, NSDefaultRunLoopMode, NSPoint,
    NSRect, NSSize, NSString,
};
use objc2_quartz_core::{CAMetalDrawable, CAMetalLayer};

use crate::{
    device::{Gpu, Raw, Surface, Texture, sealed},
    display::{Configuration, ScreenEdr},
    format::Format,
    keycode,
    modifiers::Modifiers,
};
use std::cell::{Cell, OnceCell};
use std::sync::atomic::{AtomicBool, Ordering};

const DRAWABLES: usize = 3;
const CORE_EVENTS: u32 = u32::from_be_bytes(*b"aevt");
const QUIT_EVENT: u32 = u32::from_be_bytes(*b"quit");

static SIGNALLED: AtomicBool = AtomicBool::new(false);

struct Requests {
    quit: Cell<bool>,
    reply: Cell<NSAppleEventManagerSuspensionID>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "AionTerminator"]
    #[ivars = Requests]
    struct Terminator;

    unsafe impl NSObjectProtocol for Terminator {}

    unsafe impl NSApplicationDelegate for Terminator {
        #[unsafe(method(applicationShouldTerminate:))]
        fn should_terminate(&self, _: &NSApplication) -> NSApplicationTerminateReply {
            self.ivars().quit.set(true);
            NSApplicationTerminateReply::TerminateCancel
        }
    }

    impl Terminator {
        #[unsafe(method(handleQuit:withReply:))]
        fn handle_quit(&self, _: &AnyObject, _: &AnyObject) {
            self.answer();
            let pending = NSAppleEventManager::sharedAppleEventManager().suspendCurrentAppleEvent();
            self.ivars().reply.set(pending);
            self.ivars().quit.set(true);
        }
    }
);

thread_local! {
    static TERMINATOR: OnceCell<Retained<Terminator>> = const { OnceCell::new() };
}

impl Terminator {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Requests {
            quit: Cell::new(false),
            reply: Cell::new(std::ptr::null()),
        });
        unsafe { msg_send![super(this), init] }
    }

    fn shared(mtm: MainThreadMarker) -> Retained<Self> {
        TERMINATOR.with(|t| t.get_or_init(|| Self::new(mtm)).clone())
    }

    fn install(&self, app: &NSApplication) {
        app.setDelegate(Some(ProtocolObject::from_ref(self)));
        route_quit_events(self);
        report_signals_as_quit();
    }

    fn take(&self) -> bool {
        self.ivars().quit.replace(false) | SIGNALLED.swap(false, Ordering::SeqCst)
    }

    fn answer(&self) {
        let pending = self.ivars().reply.replace(std::ptr::null());
        if !pending.is_null() {
            answer_quit_event(pending);
        }
    }
}

fn route_quit_events(terminator: &Terminator) {
    let events = NSAppleEventManager::sharedAppleEventManager();
    unsafe {
        let _: () = msg_send![
            &events,
            setEventHandler: terminator,
            andSelector: sel!(handleQuit:withReply:),
            forEventClass: CORE_EVENTS,
            andEventID: QUIT_EVENT
        ];
    }
}

fn answer_quit_event(pending: NSAppleEventManagerSuspensionID) {
    unsafe {
        NSAppleEventManager::sharedAppleEventManager().resumeWithSuspensionID(pending);
    }
}

extern "C" fn quit_on_signal(_: libc::c_int) {
    SIGNALLED.store(true, Ordering::SeqCst);
}

fn report_signals_as_quit() {
    let action = libc::sigaction {
        sa_sigaction: quit_on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t,
        sa_mask: 0,
        sa_flags: libc::SA_RESETHAND,
    };
    for signal in [libc::SIGINT, libc::SIGTERM] {
        unsafe {
            libc::sigaction(signal, &action, std::ptr::null_mut());
        }
    }
}

fn window_size(width: f64, height: f64) -> Result<()> {
    ensure!(
        width.is_finite() && height.is_finite() && width > 0. && height > 0.,
        "window size {width}x{height} is not a positive finite size"
    );
    Ok(())
}

pub fn host_time_us() -> u64 {
    (objc2_foundation::NSProcessInfo::processInfo().systemUptime() * 1e6).round() as u64
}

pub struct Window {
    app: Retained<NSApplication>,
    window: Retained<NSWindow>,
    view: Retained<NSView>,
    layer: Retained<CAMetalLayer>,
    label: aion_build::Slot<crate::label::Label>,
    open: bool,
    focused: bool,
    modifiers: Modifiers,
    format: Cell<Option<(Format, u64)>>,
    terminator: Retained<Terminator>,
}

pub struct Frame {
    texture: Texture,
}
impl Frame {
    pub fn width(&self) -> u32 {
        self.texture.width()
    }
    pub fn height(&self) -> u32 {
        self.texture.height()
    }
    pub fn format(&self) -> Format {
        self.texture.format()
    }
}
impl sealed::Surface for Frame {
    fn texture(&self) -> &Texture {
        &self.texture
    }
}
impl Surface for Frame {}

pub struct Drawable {
    drawable: Raw<dyn CAMetalDrawable>,
    frame: Frame,
}
impl Drawable {
    pub fn target(&self) -> &Frame {
        &self.frame
    }
    pub fn present(self, gpu: &Gpu) -> Result<()> {
        gpu.owns(self.frame.texture.owner)?;
        let mut encoder = gpu.encoder()?;
        encoder.present(objc2::runtime::ProtocolObject::from_ref(&*self.drawable));
        gpu.submit(encoder)?;
        Ok(())
    }
}

pub enum Acquire {
    Ready(Drawable),
    Occluded,
    Timeout,
}

pub use crate::label::LabelState;

#[derive(Clone, Debug, Default)]
pub struct LayerState {
    pub wants_edr: bool,
    pub pixel_format: u64,
    pub colorspace: Option<String>,
    pub contents_scale: f64,
}

fn new_titled_window(mtm: MainThreadMarker, rect: NSRect) -> Retained<NSWindow> {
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

fn make_view_the_layer_delegate(layer: &CAMetalLayer, view: &NSView) {
    unsafe {
        let _: () = objc2::msg_send![layer, setDelegate: view];
    }
}

fn dequeue_pending_event(app: &NSApplication) -> Option<Retained<NSEvent>> {
    unsafe {
        app.nextEventMatchingMask_untilDate_inMode_dequeue(
            NSEventMask::Any,
            Some(&NSDate::distantPast()),
            NSDefaultRunLoopMode,
            true,
        )
    }
}

impl Window {
    pub fn open(title: &str, width: f64, height: f64) -> Result<Self> {
        window_size(width, height)?;
        let mtm = MainThreadMarker::new()
            .ok_or_else(|| anyhow::anyhow!("AppKit requires the main thread"))?;
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
        app.finishLaunching();
        let terminator = Terminator::shared(mtm);
        terminator.install(&app);
        let rect = NSRect::new(NSPoint::new(0., 0.), NSSize::new(width, height));
        let window = new_titled_window(mtm, rect);
        window.setTitle(&NSString::from_str(title));
        let view = NSView::initWithFrame(NSView::alloc(mtm), rect);
        let layer = CAMetalLayer::new();
        layer.setContentsScale(window.backingScaleFactor());
        view.setWantsLayer(true);
        view.setLayer(Some(&layer));
        make_view_the_layer_delegate(&layer, &view);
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
            label: aion_build::Slot::default(),
            open: true,
            focused: false,
            modifiers: Modifiers::default(),
            format: Cell::new(None),
            terminator,
        })
    }

    pub fn configure(&self, gpu: &Gpu, c: &Configuration) {
        let l = &self.layer;
        l.setDevice(Some(&gpu.device));
        l.setPixelFormat(c.format().metal());
        l.setFramebufferOnly(false);
        if l.wantsExtendedDynamicRangeContent() != c.edr() {
            l.setWantsExtendedDynamicRangeContent(c.edr());
        }
        let space = objc2_core_graphics::CGColorSpace::with_name(Some(&CFString::from_static_str(
            c.color_space().name(),
        )));
        l.setColorspace(space.as_deref());
        l.setMaximumDrawableCount(DRAWABLES);
        l.setDrawableSize(CGSize::new(f64::from(c.width()), f64::from(c.height())));
        l.setAllowsNextDrawableTimeout(false);
        l.setDisplaySyncEnabled(true);
        l.setOpaque(true);
        self.format.set(Some((c.format(), gpu.id)));
    }

    pub fn next_drawable(&self) -> Result<Option<Drawable>> {
        let (format, owner) = self
            .format
            .get()
            .ok_or_else(|| anyhow::anyhow!("acquire before the layer was configured"))?;
        let next = objc2::rc::autoreleasepool(|_| self.layer.nextDrawable());
        Ok(next.map(|drawable| {
            let texture = Texture::wrap(drawable.texture(), format, owner);
            Drawable {
                drawable,
                frame: Frame { texture },
            }
        }))
    }

    pub fn acquire(&self) -> Result<Acquire> {
        if self.format.get().is_none() {
            anyhow::bail!("acquire before the layer was configured");
        }
        if self.occluded() {
            return Ok(Acquire::Occluded);
        }
        Ok(match self.next_drawable()? {
            Some(drawable) => Acquire::Ready(drawable),
            None => Acquire::Timeout,
        })
    }

    pub fn scale(&self) -> f64 {
        self.window.backingScaleFactor()
    }

    pub fn points(&self) -> (f64, f64) {
        let b = self.view.bounds();
        (b.size.width, b.size.height)
    }

    pub fn pixels(&self) -> (u32, u32) {
        let s = self.scale();
        if (self.layer.contentsScale() - s).abs() > 1e-9 {
            self.layer.setContentsScale(s);
            if let Some(label) = self.label.get() {
                label.rescale(s);
            }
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
            .map(|name: CFRetained<CFString>| name.to_string());
        LayerState {
            wants_edr: self.layer.wantsExtendedDynamicRangeContent(),
            pixel_format: self.layer.pixelFormat().0 as u64,
            colorspace,
            contents_scale: self.layer.contentsScale(),
        }
    }

    pub fn show_label(&mut self, dev: aion_build::Dev, device: &aion_present::device::Device) {
        let text = aion_build::label(dev, &device.line());
        self.label.put(
            dev,
            crate::label::Label::attach(&self.layer, &text, self.scale()),
        );
    }

    pub fn label(&self, _: aion_build::Dev) -> Option<LabelState> {
        self.label.get().map(|l| l.state(&self.layer))
    }

    pub fn is_open(&self) -> bool {
        self.open && (self.window.isVisible() || self.hidden())
    }

    pub fn hidden(&self) -> bool {
        self.window.isMiniaturized() || self.app.isHidden()
    }

    pub fn occluded(&self) -> bool {
        !self
            .window
            .occlusionState()
            .contains(NSWindowOcclusionState::Visible)
    }

    pub fn focused(&self) -> bool {
        self.open && self.app.isActive() && self.window.isKeyWindow() && !self.hidden()
    }

    fn focus_change(&mut self, emit: &mut impl FnMut(Timed)) {
        let focused = self.focused();
        if focused != self.focused {
            self.focused = focused;
            if !focused {
                self.modifiers.clear();
            }
            emit(Timed {
                event: WindowEvent::Focus(focused),
                at_us: host_time_us(),
            });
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

    pub fn poll(&mut self, mut emit: impl FnMut(Timed)) {
        objc2::rc::autoreleasepool(|_| self.drain(&mut emit));
    }

    fn drain(&mut self, emit: &mut impl FnMut(Timed)) {
        self.focus_change(emit);
        while let Some(event) = dequeue_pending_event(&self.app) {
            let kind = event.r#type();
            let at_us = (event.timestamp() * 1e6).round() as u64;
            let mut send = |event| emit(Timed { event, at_us });
            match kind {
                NSEventType::FlagsChanged => {
                    let flags = event.modifierFlags().0 as u64;
                    self.modifiers
                        .flags_changed(event.keyCode(), flags, |e| send(e.event()));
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
                        send(WindowEvent::Quit);
                    } else {
                        let code = event.keyCode();
                        send(WindowEvent::Key {
                            key: keycode::key(code).unwrap_or(Key::Unidentified),
                            native: u32::from(code),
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
                        NSEventType::LeftMouseDown => PointerPhase::Down,
                        NSEventType::LeftMouseUp => PointerPhase::Up,
                        _ => PointerPhase::Drag,
                    };
                    send(WindowEvent::Pointer {
                        x: p.x,
                        y: h - p.y,
                        phase,
                    });
                }
                _ => {}
            }
            self.app.sendEvent(&event);
            self.focus_change(emit);
        }
        self.focus_change(emit);
        if let Some(label) = self.label.get() {
            label.fit(&self.layer);
        }
        if self.terminator.take() {
            emit(Timed {
                event: WindowEvent::Quit,
                at_us: host_time_us(),
            });
        }
        if self.open && !self.is_open() {
            self.open = false;
            emit(Timed {
                event: WindowEvent::Quit,
                at_us: host_time_us(),
            });
        }
    }

    pub fn close(&mut self) {
        if self.open {
            self.window.close();
            self.open = false;
        }
        self.poll(|_| {});
        self.terminator.answer();
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_open_at_positive_finite_sizes() {
        for (w, h) in [
            (0., 10.),
            (10., -1.),
            (f64::NAN, 10.),
            (10., f64::INFINITY),
            (f64::NEG_INFINITY, 1.),
            (-0., 5.),
        ] {
            assert!(window_size(w, h).is_err(), "{w}x{h}");
            assert!(Window::open("refused", w, h).is_err());
        }
        assert!(window_size(0.5, 1e6).is_ok());
    }
}
