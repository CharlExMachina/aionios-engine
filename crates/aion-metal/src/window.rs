use aion_present::{Key, PointerPhase, Timed, WindowEvent};
use anyhow::{Result, ensure};
use dispatch2::{
    _dispatch_source_type_signal, DispatchObject, DispatchQueue, DispatchRetained, DispatchSource,
};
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
    NSRect, NSRunLoop, NSSize, NSString, ns_string,
};
use objc2_quartz_core::{CAMetalDrawable, CAMetalLayer};

use objc2_metal::MTLDevice;

use aion_build::Dev;

use crate::{
    device::{Gpu, Raw, Surface, Texture, TextureDesc, new_texture, sealed},
    display::{self, Configuration, ScreenEdr},
    encode::Completion,
    format::Format,
    keycode,
    modifiers::Modifiers,
};
use std::cell::{Cell, OnceCell, RefCell};
use std::ffi::{OsString, c_void};
use std::io::{self, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::process::parent_id;
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, OnceLock, PoisonError};

const DRAWABLES: usize = 3;
const OFFSCREEN_SCALE: f64 = 2.;
const CARGO_BIN_EXE: &str = "CARGO_BIN_EXE_";
const LAUNCHD: u32 = 1;
const CORE_EVENTS: u32 = u32::from_be_bytes(*b"aevt");
const QUIT_EVENT: u32 = u32::from_be_bytes(*b"quit");
const QUIT_SIGNALS: [libc::c_int; 2] = [libc::SIGINT, libc::SIGTERM];

static SIGNALLED: AtomicBool = AtomicBool::new(false);
static SIGNAL_SOURCES: OnceLock<[DispatchRetained<DispatchSource>; 2]> = OnceLock::new();
static REGISTERED: Mutex<usize> = Mutex::new(0);
static REGISTERING: Condvar = Condvar::new();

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
    }

    fn take(&self) -> bool {
        self.ivars().quit.replace(false) | signalled()
    }

    fn pending(&self) -> bool {
        self.ivars().quit.get() || SIGNALLED.load(Ordering::SeqCst)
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

fn signalled() -> bool {
    SIGNALLED.swap(false, Ordering::SeqCst)
}

extern "C" fn record_signal(_: *mut c_void) {
    SIGNALLED.store(true, Ordering::SeqCst);
    DispatchQueue::main().exec_async(|| {});
}

extern "C" fn count_registration(_: *mut c_void) {
    *REGISTERED.lock().unwrap_or_else(PoisonError::into_inner) += 1;
    REGISTERING.notify_all();
}

fn new_signal_source(signal: libc::c_int) -> DispatchRetained<DispatchSource> {
    unsafe {
        let signals = (&raw const _dispatch_source_type_signal).cast_mut();
        DispatchSource::new(signals, signal as usize, 0, None)
    }
}

extern "C" fn leave_signal_to_its_source(_: libc::c_int) {}

fn catch_first_signals() {
    let action = libc::sigaction {
        sa_sigaction: leave_signal_to_its_source as extern "C" fn(libc::c_int)
            as libc::sighandler_t,
        sa_mask: 0,
        sa_flags: libc::SA_RESETHAND,
    };
    for signal in QUIT_SIGNALS {
        unsafe {
            libc::sigaction(signal, &action, std::ptr::null_mut());
        }
    }
}

fn report_signals_as_quit() {
    SIGNAL_SOURCES.get_or_init(|| {
        let sources = QUIT_SIGNALS.map(|signal| {
            let source = new_signal_source(signal);
            source.set_event_handler_f(record_signal);
            source.set_registration_handler_f(count_registration);
            source.resume();
            source
        });
        let mut registered = REGISTERED.lock().unwrap_or_else(PoisonError::into_inner);
        while *registered < sources.len() {
            registered = REGISTERING
                .wait(registered)
                .unwrap_or_else(PoisonError::into_inner);
        }
        sources
    });
    catch_first_signals();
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

mod player;
pub use player::{FrameReport, Player, Waker};

pub struct Window(Rc<Host>);

enum Host {
    Screen(Screen),
    Offscreen(Offscreen),
}

struct Screen {
    app: Retained<NSApplication>,
    window: Retained<NSWindow>,
    view: Retained<NSView>,
    layer: Retained<CAMetalLayer>,
    label: RefCell<aion_build::Slot<crate::label::Label>>,
    view_events: Retained<player::ViewEvents>,
    open: Cell<bool>,
    focused: Cell<bool>,
    modifiers: RefCell<Modifiers>,
    format: Cell<Option<(Format, u64)>>,
    terminator: Retained<Terminator>,
}

struct Offscreen {
    dev: Dev,
    points: (f64, f64),
    open: Cell<bool>,
    target: RefCell<Option<Target>>,
    last: Rc<Cell<Option<Completion>>>,
}

struct Target {
    device: Raw<dyn MTLDevice>,
    owner: u64,
    config: Configuration,
    texture: Option<Texture>,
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
    shown: Shown,
    frame: Frame,
}

enum Shown {
    Layer(Raw<dyn CAMetalDrawable>),
    Offscreen(Dev, Rc<Cell<Option<Completion>>>),
}

impl Drawable {
    fn layer(drawable: Raw<dyn CAMetalDrawable>, format: Format, owner: u64) -> Self {
        let texture = Texture::wrap(drawable.texture(), format, owner);
        Self {
            shown: Shown::Layer(drawable),
            frame: Frame { texture },
        }
    }

    pub fn target(&self) -> &Frame {
        &self.frame
    }
    pub fn present(self, gpu: &Gpu) -> Result<()> {
        gpu.owns(self.frame.texture.owner)?;
        let mut encoder = gpu.encoder()?;
        if let Shown::Layer(drawable) = &self.shown {
            encoder.present(ProtocolObject::from_ref(&**drawable));
        }
        let done = gpu.submit(encoder)?;
        if let Shown::Offscreen(_offscreen, last) = self.shown {
            last.set(Some(done));
        }
        Ok(())
    }
}

pub enum Acquire {
    Ready(Drawable),
    Occluded,
}

pub use crate::label::LabelState;

#[derive(Clone, Debug, Default)]
pub struct LayerState {
    pub display_sync: Option<bool>,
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

fn next_pending_event(app: &NSApplication, dequeue: bool) -> Option<Retained<NSEvent>> {
    unsafe {
        app.nextEventMatchingMask_untilDate_inMode_dequeue(
            NSEventMask::Any,
            Some(&NSDate::distantPast()),
            NSDefaultRunLoopMode,
            dequeue,
        )
    }
}

fn wait_for_input() {
    let _ = NSRunLoop::mainRunLoop().runMode_beforeDate(
        ns_string!("kCFRunLoopDefaultMode"),
        &NSDate::distantFuture(),
    );
}

fn next_drawable(layer: &CAMetalLayer) -> Result<Retained<ProtocolObject<dyn CAMetalDrawable>>> {
    objc2::rc::autoreleasepool(|_| layer.nextDrawable()).ok_or_else(|| {
        let size = layer.drawableSize();
        let cause = if layer.device().is_none() {
            "it has no device".to_string()
        } else if size.width < 1. || size.height < 1. {
            format!("its drawable size {}x{} is empty", size.width, size.height)
        } else {
            format!(
                "its device could not allocate a pixel format {} drawable at {}x{}, so the GPU was lost or out of memory",
                layer.pixelFormat().0,
                size.width,
                size.height
            )
        };
        anyhow::anyhow!("the layer gave no drawable: {cause}")
    })
}

pub(crate) fn cargo_test_driver(
    _: Dev,
    vars: impl IntoIterator<Item = (OsString, OsString)>,
    exe: &Path,
    parent: u32,
) -> Result<Option<u32>> {
    let prefix = std::hint::black_box(CARGO_BIN_EXE);
    let named: Vec<OsString> = vars
        .into_iter()
        .filter(|(name, _)| name.to_str().is_some_and(|n| n.starts_with(prefix)))
        .map(|(_, path)| path)
        .collect();
    if named.is_empty() {
        return Ok(None);
    }
    let exe = exe.canonicalize()?;
    if !named
        .iter()
        .any(|path| Path::new(path).canonicalize().is_ok_and(|path| path == exe))
    {
        return Ok(None);
    }
    ensure!(
        parent != LAUNCHD,
        "the Cargo test that started {} has exited",
        exe.display()
    );
    Ok(Some(parent))
}

fn end_with(_: Dev, driver: u32) -> Result<()> {
    let exit = watch_exit(driver)?;
    ensure!(
        parent_id() == driver,
        "the Cargo test that started this run, pid {driver}, has exited"
    );
    std::thread::Builder::new()
        .name("aion-metal driver".into())
        .spawn(move || {
            let reason = match wait_for_exit(&exit) {
                Ok(_) => format!("its driver, pid {driver}, exited"),
                Err(e) => format!("its driver, pid {driver}, cannot be watched: {e}"),
            };
            let _ = writeln!(io::stderr(), "aion-metal: offscreen run ends: {reason}");
            exit_without_handlers(1)
        })?;
    Ok(())
}

pub(crate) fn exit_without_handlers(status: i32) -> ! {
    unsafe { libc::_exit(status) }
}

pub(crate) fn watch_exit(pid: u32) -> io::Result<OwnedFd> {
    let change = libc::kevent {
        ident: pid as libc::uintptr_t,
        filter: libc::EVFILT_PROC,
        flags: libc::EV_ADD,
        fflags: libc::NOTE_EXIT | libc::NOTE_EXITSTATUS,
        data: 0,
        udata: std::ptr::null_mut(),
    };
    unsafe {
        let raw = libc::kqueue();
        if raw < 0 {
            return Err(io::Error::last_os_error());
        }
        let queue = OwnedFd::from_raw_fd(raw);
        let added = libc::kevent(
            queue.as_raw_fd(),
            &change,
            1,
            std::ptr::null_mut(),
            0,
            std::ptr::null(),
        );
        if added < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(queue)
    }
}

pub(crate) fn wait_for_exit(queue: &OwnedFd) -> io::Result<i32> {
    let mut event = libc::kevent {
        ident: 0,
        filter: 0,
        flags: 0,
        fflags: 0,
        data: 0,
        udata: std::ptr::null_mut(),
    };
    loop {
        let got = unsafe {
            libc::kevent(
                queue.as_raw_fd(),
                std::ptr::null(),
                0,
                &mut event,
                1,
                std::ptr::null(),
            )
        };
        if got > 0 {
            return Ok(event.data as i32);
        }
        let error = io::Error::last_os_error();
        if error.kind() != io::ErrorKind::Interrupted {
            return Err(error);
        }
    }
}

fn pixels_of((w, h): (f64, f64), s: f64) -> (u32, u32) {
    (
        (w * s).round().max(1.) as u32,
        (h * s).round().max(1.) as u32,
    )
}

impl Window {
    pub fn open(title: &str, width: f64, height: f64) -> Result<Self> {
        window_size(width, height)?;
        let mtm = MainThreadMarker::new()
            .ok_or_else(|| anyhow::anyhow!("AppKit requires the main thread"))?;
        let driven = match aion_build::dev() {
            Some(dev) => Self::driven(dev, width, height)?,
            None => None,
        };
        let window = match driven {
            Some(window) => window,
            None => Self(Rc::new(Host::Screen(Screen::open(
                mtm, title, width, height,
            )?))),
        };
        report_signals_as_quit();
        Ok(window)
    }

    fn driven(dev: Dev, width: f64, height: f64) -> Result<Option<Self>> {
        let exe = std::env::current_exe()?;
        let Some(driver) = cargo_test_driver(dev, std::env::vars_os(), &exe, parent_id())? else {
            return Ok(None);
        };
        end_with(dev, driver)?;
        Self::offscreen(dev, width, height).map(Some)
    }

    pub fn offscreen(dev: Dev, width: f64, height: f64) -> Result<Self> {
        window_size(width, height)?;
        Ok(Self(Rc::new(Host::Offscreen(Offscreen {
            dev,
            points: (width, height),
            open: Cell::new(true),
            target: RefCell::new(None),
            last: Rc::default(),
        }))))
    }

    pub fn configure(&self, gpu: &Gpu, c: &Configuration) {
        match &*self.0 {
            Host::Screen(s) => s.configure(gpu, c),
            Host::Offscreen(o) => o.configure(gpu, c),
        }
    }

    pub fn acquire(&self) -> Result<Acquire> {
        match &*self.0 {
            Host::Screen(s) => {
                ensure!(!s.view_events.attached(), "a player owns this window");
                s.acquire()
            }
            Host::Offscreen(o) => o.acquire(),
        }
    }

    pub fn scale(&self) -> f64 {
        match &*self.0 {
            Host::Screen(s) => s.scale(),
            Host::Offscreen(_) => OFFSCREEN_SCALE,
        }
    }

    pub fn points(&self) -> (f64, f64) {
        match &*self.0 {
            Host::Screen(s) => s.points(),
            Host::Offscreen(o) => o.points,
        }
    }

    pub fn pixels(&self) -> (u32, u32) {
        match &*self.0 {
            Host::Screen(s) => s.pixels(),
            Host::Offscreen(o) => pixels_of(o.points, OFFSCREEN_SCALE),
        }
    }

    pub fn layer_state(&self) -> LayerState {
        match &*self.0 {
            Host::Screen(s) => s.layer_state(),
            Host::Offscreen(o) => o.layer_state(),
        }
    }

    pub fn show_label(&mut self, dev: aion_build::Dev, device: &aion_present::device::Device) {
        if let Host::Screen(s) = &*self.0 {
            s.show_label(dev, device);
        }
    }

    pub fn label(&self, dev: aion_build::Dev) -> Option<LabelState> {
        match &*self.0 {
            Host::Screen(s) => s.label(dev),
            Host::Offscreen(_) => None,
        }
    }

    pub fn is_open(&self) -> bool {
        match &*self.0 {
            Host::Screen(s) => s.is_open(),
            Host::Offscreen(o) => o.open.get(),
        }
    }

    pub fn hidden(&self) -> bool {
        match &*self.0 {
            Host::Screen(s) => s.hidden(),
            Host::Offscreen(_) => false,
        }
    }

    pub fn occluded(&self) -> bool {
        match &*self.0 {
            Host::Screen(s) => s.occluded(),
            Host::Offscreen(_) => false,
        }
    }

    pub fn focused(&self) -> bool {
        match &*self.0 {
            Host::Screen(s) => s.focused(),
            Host::Offscreen(_) => false,
        }
    }

    pub fn screen_edr(&self) -> Option<ScreenEdr> {
        match &*self.0 {
            Host::Screen(s) => s.screen_edr(),
            Host::Offscreen(o) => Some(display::offscreen(o.dev)),
        }
    }

    pub fn poll(&mut self, mut emit: impl FnMut(Timed)) {
        match &*self.0 {
            Host::Screen(s) => s.poll(emit),
            Host::Offscreen(_) => {
                if signalled() {
                    emit(Timed {
                        event: WindowEvent::Quit,
                        at_us: host_time_us(),
                    });
                }
            }
        }
    }

    pub fn wait_for_event(&self) {
        if let Host::Screen(s) = &*self.0 {
            s.wait_for_event(false);
        }
    }

    pub fn notice(&self, message: &str) {
        if let Host::Screen(s) = &*self.0 {
            let label = NSString::from_str(message);
            if objc2::available!(macos = 11.0) {
                s.window.setSubtitle(&label);
            } else {
                s.window.setTitle(&label);
            }
        }
    }

    pub fn wait_while_occluded(&self) {
        if let Host::Screen(s) = &*self.0 {
            s.wait_for_event(true);
        }
    }

    pub fn close(&mut self) {
        match &*self.0 {
            Host::Screen(s) => s.close(),
            Host::Offscreen(o) => {
                o.open.set(false);
                o.target.replace(None);
            }
        }
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        self.close();
    }
}

impl Offscreen {
    fn configure(&self, gpu: &Gpu, c: &Configuration) {
        self.target.replace(Some(Target {
            device: gpu.device.clone(),
            owner: gpu.id,
            config: *c,
            texture: None,
        }));
    }

    fn acquire(&self) -> Result<Acquire> {
        let mut target = self.target.borrow_mut();
        let target = target
            .as_mut()
            .ok_or_else(|| anyhow::anyhow!("acquire before the layer was configured"))?;
        ensure!(
            Rc::strong_count(&self.last) == 1,
            "acquire while the last offscreen frame is still live: present or drop it first"
        );
        if let Some(done) = self.last.take() {
            done.wait()?;
        }
        let texture = match &target.texture {
            Some(texture) => texture.clone(),
            None => {
                let c = target.config;
                let desc = TextureDesc {
                    width: c.width(),
                    height: c.height(),
                    format: c.format(),
                    mips: 1,
                    samples: 1,
                };
                let texture = new_texture(&target.device, desc, target.owner)?;
                target.texture.insert(texture).clone()
            }
        };
        Ok(Acquire::Ready(Drawable {
            shown: Shown::Offscreen(self.dev, self.last.clone()),
            frame: Frame { texture },
        }))
    }

    fn layer_state(&self) -> LayerState {
        let mut state = LayerState {
            contents_scale: OFFSCREEN_SCALE,
            ..Default::default()
        };
        if let Some(t) = &*self.target.borrow() {
            state.wants_edr = t.config.edr();
            state.pixel_format = t.config.format().metal().0 as u64;
            state.colorspace = Some(t.config.color_space().name().to_string());
        }
        state
    }
}

impl Screen {
    fn open(mtm: MainThreadMarker, title: &str, width: f64, height: f64) -> Result<Self> {
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
        app.finishLaunching();
        let terminator = Terminator::shared(mtm);
        terminator.install(&app);
        let rect = NSRect::new(NSPoint::new(0., 0.), NSSize::new(width, height));
        let window = new_titled_window(mtm, rect);
        window.setTitle(&NSString::from_str(title));
        let view_events = player::ViewEvents::install(mtm, &window);
        let view = NSView::initWithFrame(NSView::alloc(mtm), rect);
        let layer = CAMetalLayer::new();
        layer.setMaximumDrawableCount(DRAWABLES);
        layer.setAllowsNextDrawableTimeout(false);
        layer.setDisplaySyncEnabled(false);
        layer.setFramebufferOnly(false);
        layer.setOpaque(true);
        layer.setContentsScale(window.backingScaleFactor());
        view.setWantsLayer(true);
        view.setLayer(Some(&layer));
        make_view_the_layer_delegate(&layer, &view);
        window.setContentView(Some(&view));
        window.setAcceptsMouseMovedEvents(true);
        window.center();
        window.makeKeyAndOrderFront(None);
        app.activate();
        window.orderFrontRegardless();
        ensure!(window.isVisible(), "window failed to open");
        Ok(Self {
            app,
            window,
            view,
            layer,
            label: RefCell::default(),
            view_events,
            open: Cell::new(true),
            focused: Cell::new(false),
            modifiers: RefCell::default(),
            format: Cell::new(None),
            terminator,
        })
    }

    fn configure(&self, gpu: &Gpu, c: &Configuration) {
        let l = &self.layer;
        l.setDevice(Some(&gpu.device));
        l.setPixelFormat(c.format().metal());
        if l.wantsExtendedDynamicRangeContent() != c.edr() {
            l.setWantsExtendedDynamicRangeContent(c.edr());
        }
        let space = objc2_core_graphics::CGColorSpace::with_name(Some(&CFString::from_static_str(
            c.color_space().name(),
        )));
        l.setColorspace(space.as_deref());
        l.setDrawableSize(CGSize::new(f64::from(c.width()), f64::from(c.height())));
        self.view_events.invalidate();
        self.format.set(Some((c.format(), gpu.id)));
    }

    fn acquire(&self) -> Result<Acquire> {
        let (format, owner) = self
            .format
            .get()
            .ok_or_else(|| anyhow::anyhow!("acquire before the layer was configured"))?;
        if self.occluded() {
            return Ok(Acquire::Occluded);
        }
        let drawable = next_drawable(&self.layer)?;
        Ok(Acquire::Ready(Drawable::layer(drawable, format, owner)))
    }

    fn scale(&self) -> f64 {
        self.window.backingScaleFactor()
    }

    fn points(&self) -> (f64, f64) {
        let b = self.view.bounds();
        (b.size.width, b.size.height)
    }

    fn pixels(&self) -> (u32, u32) {
        let s = self.scale();
        if (self.layer.contentsScale() - s).abs() > 1e-9 {
            self.layer.setContentsScale(s);
            if let Some(label) = self.label.borrow().get() {
                label.rescale(s);
            }
        }
        pixels_of(self.points(), s)
    }

    fn layer_state(&self) -> LayerState {
        let colorspace = self
            .layer
            .colorspace()
            .and_then(|c| objc2_core_graphics::CGColorSpace::name(Some(&c)))
            .map(|name: CFRetained<CFString>| name.to_string());
        LayerState {
            display_sync: Some(self.layer.displaySyncEnabled()),
            wants_edr: self.layer.wantsExtendedDynamicRangeContent(),
            pixel_format: self.layer.pixelFormat().0 as u64,
            colorspace,
            contents_scale: self.layer.contentsScale(),
        }
    }

    fn show_label(&self, dev: aion_build::Dev, device: &aion_present::device::Device) {
        let text = aion_build::label(dev, &device.line());
        self.label.borrow_mut().put(
            dev,
            crate::label::Label::attach(&self.layer, &text, self.scale()),
        );
    }

    fn label(&self, _: aion_build::Dev) -> Option<LabelState> {
        self.label.borrow().get().map(|l| l.state(&self.layer))
    }

    fn is_open(&self) -> bool {
        self.open.get() && (self.window.isVisible() || self.hidden())
    }

    fn hidden(&self) -> bool {
        self.window.isMiniaturized() || self.app.isHidden()
    }

    fn occluded(&self) -> bool {
        !self
            .window
            .occlusionState()
            .contains(NSWindowOcclusionState::Visible)
    }

    fn focused(&self) -> bool {
        self.open.get() && self.app.isActive() && self.window.isKeyWindow() && !self.hidden()
    }

    fn focus_change(&self, emit: &mut impl FnMut(Timed)) {
        let focused = self.focused();
        if focused != self.focused.get() {
            self.focused.set(focused);
            if !focused {
                self.modifiers.borrow_mut().clear();
            }
            emit(Timed {
                event: WindowEvent::Focus(focused),
                at_us: host_time_us(),
            });
        }
    }

    fn screen_edr(&self) -> Option<ScreenEdr> {
        let screen: Retained<NSScreen> = self.window.screen()?;
        Some(ScreenEdr {
            current: screen.maximumExtendedDynamicRangeColorComponentValue(),
            potential: screen.maximumPotentialExtendedDynamicRangeColorComponentValue(),
            reference: screen.maximumReferenceExtendedDynamicRangeColorComponentValue(),
            offscreen: None,
        })
    }

    fn poll(&self, mut emit: impl FnMut(Timed)) {
        objc2::rc::autoreleasepool(|_| self.drain(&mut emit));
    }

    fn wait_for_event(&self, occlusion_only: bool) {
        objc2::rc::autoreleasepool(|_| {
            let queued = next_pending_event(&self.app, false).is_some();
            if !queued
                && self.is_open()
                && (!occlusion_only || self.hidden() || self.occluded())
                && !self.terminator.pending()
            {
                wait_for_input();
            }
        });
    }

    fn drain(&self, emit: &mut impl FnMut(Timed)) {
        self.focus_change(emit);
        while let Some(event) = next_pending_event(&self.app, true) {
            let kind = event.r#type();
            let at_us = (event.timestamp() * 1e6).round() as u64;
            let mut send = |event| emit(Timed { event, at_us });
            match kind {
                NSEventType::FlagsChanged => {
                    let flags = event.modifierFlags().0 as u64;
                    self.modifiers
                        .borrow_mut()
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
                        let key = keycode::key(code).unwrap_or(Key::Unidentified);
                        if self
                            .view_events
                            .control(key, down, down && event.isARepeat())
                        {
                            continue;
                        }
                        send(WindowEvent::Key {
                            key,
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
        if let Some(label) = self.label.borrow().get() {
            label.fit(&self.layer);
        }
        if self.terminator.take() {
            emit(Timed {
                event: WindowEvent::Quit,
                at_us: host_time_us(),
            });
        }
        if self.open.get() && !self.is_open() {
            self.open.set(false);
            emit(Timed {
                event: WindowEvent::Quit,
                at_us: host_time_us(),
            });
        }
    }

    fn close(&self) {
        if self.open.get() {
            self.window.close();
            self.open.set(false);
        }
        self.poll(|_| {});
        self.terminator.answer();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dev() -> Dev {
        aion_build::dev().expect("aion-metal tests build aion-build with dev")
    }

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
            assert!(Window::offscreen(dev(), w, h).is_err());
        }
        assert!(window_size(0.5, 1e6).is_ok());
    }

    #[test]
    fn an_offscreen_window_presents_each_negotiated_output_without_a_screen() {
        use aion_present::display::{Display, DrawOutcome, VSync};
        let gpu = Rc::new(Gpu::new().unwrap());
        let mut window = Window::offscreen(dev(), 160., 90.).unwrap();
        assert_eq!(
            (window.points(), window.scale(), window.pixels()),
            ((160., 90.), 2., (320, 180))
        );
        assert!(window.is_open() && !window.hidden() && !window.occluded() && !window.focused());
        assert!(window.acquire().is_err());
        assert_eq!(window.screen_edr(), Some(display::offscreen(dev())));
        let (w, h) = window.pixels();
        let scene = gpu
            .texture(TextureDesc {
                width: w,
                height: h,
                format: Format::Rgba16Float,
                mips: 1,
                samples: 1,
            })
            .unwrap();
        let grey: Vec<u8> = (0..w * h)
            .flat_map(|_| [0x00, 0x38, 0x00, 0x38, 0x00, 0x38, 0x00, 0x3c])
            .collect();
        gpu.write_texture(&scene, 0, &grey).unwrap();
        for hdr in [false, true] {
            let prefs = aion_present::Preferences {
                hdr,
                ..Default::default()
            };
            let out = display::negotiate(window.screen_edr(), prefs);
            assert_eq!(out.signal == display::Signal::Edr, hdr);
            window.configure(&gpu, &display::configuration(&out, w, h).unwrap());
            let layer = window.layer_state();
            assert_eq!(
                (
                    layer.wants_edr,
                    layer.pixel_format,
                    layer.colorspace.as_deref(),
                    layer.contents_scale
                ),
                (
                    hdr,
                    out.format.metal().0 as u64,
                    Some(out.color_space.name()),
                    2.
                )
            );
            let pass = crate::present::PresentPass::new(&gpu, &out).unwrap();
            let want = out.target().encode([0.5; 3]);
            for _ in 0..3 {
                let Acquire::Ready(drawable) = window.acquire().unwrap() else {
                    panic!("an offscreen window always has a frame");
                };
                let frame = drawable.target();
                assert_eq!(
                    (frame.width(), frame.height(), frame.format()),
                    (w, h, out.format)
                );
                let mut encoder = gpu.encoder().unwrap();
                pass.draw(&mut encoder, frame, &scene, None, None).unwrap();
                gpu.submit(encoder).unwrap();
                let shown = crate::present::read(&gpu, frame).unwrap();
                assert!(
                    shown.iter().all(|p| (0..3)
                        .all(|c| (f64::from(p[c]) - want[c]).abs() < 2. / 255.)
                        && p[3] == 1.),
                    "presented {:?}, expected {want:?}",
                    shown[0]
                );
                drawable.present(&gpu).unwrap();
            }
            let mut player = window.player("unreadable/path", &gpu).unwrap();
            let mut pixels = Vec::new();
            for mode in [VSync::On, VSync::Off] {
                player.set_vsync(mode);
                player.request_redraw();
                assert_eq!(player.status().requested, VSync::Off);
                assert!(player.warning().is_none() && player.report(dev()).is_none());
                let outcome = player
                    .draw_if_ready(|frame| {
                        let mut encoder = gpu.encoder()?;
                        pass.draw(&mut encoder, frame, &scene, None, None)?;
                        gpu.submit(encoder)?;
                        pixels.push(crate::present::read(&gpu, frame)?);
                        Ok(())
                    })
                    .unwrap();
                assert_eq!(outcome, DrawOutcome::Submitted);
                assert_eq!(
                    player
                        .draw_if_ready(|_| panic!("no redraw was requested"))
                        .unwrap(),
                    DrawOutcome::Idle
                );
            }
            assert_eq!(pixels[0], pixels[1]);
        }
        let mut events = 0;
        window.poll(|_| events += 1);
        assert_eq!(events, 0);
        window.close();
        assert!(!window.is_open());
        assert!(window.acquire().is_err());
    }

    #[test]
    fn an_offscreen_frame_waits_for_the_last_present() {
        let gpu = Gpu::new().unwrap();
        let window = Window::offscreen(dev(), 8., 8.).unwrap();
        let out = display::negotiate(None, aion_present::Preferences::default());
        window.configure(&gpu, &display::configuration(&out, 16, 16).unwrap());
        let Host::Offscreen(offscreen) = &*window.0 else {
            panic!("Window::offscreen opened a screen window");
        };
        let unsubmitted = gpu.encoder().unwrap();
        offscreen.last.set(Some(unsubmitted.completion()));
        let refused = window.acquire().err().unwrap();
        assert!(refused.to_string().contains("never submitted"), "{refused}");
        let Acquire::Ready(drawable) = window.acquire().unwrap() else {
            panic!("an offscreen window always has a frame");
        };
        assert!(drawable.present(&Gpu::new().unwrap()).is_err());
        let Acquire::Ready(drawable) = window.acquire().unwrap() else {
            panic!("an offscreen window always has a frame");
        };
        drawable.present(&gpu).unwrap();
        offscreen.last.take().unwrap().wait().unwrap();
    }

    #[test]
    fn a_cargo_test_drives_only_the_binary_it_names() {
        let exe = std::env::current_exe().unwrap();
        let dir = exe.parent().unwrap();
        let roundabout = dir.join(".").join(exe.file_name().unwrap());
        let var = |name: &str, path: &Path| (OsString::from(name), path.as_os_str().to_owned());
        let other = var("CARGO_BIN_EXE_other", Path::new("/bin/sh"));
        let driver =
            |vars: Vec<(OsString, OsString)>, parent| cargo_test_driver(dev(), vars, &exe, parent);
        assert_eq!(driver(vec![], 42).unwrap(), None);
        assert_eq!(driver(vec![var("PATH", &exe)], 42).unwrap(), None);
        assert_eq!(driver(vec![other.clone()], 42).unwrap(), None);
        let missing = dir.join("no-such-binary");
        assert_eq!(
            driver(vec![var("CARGO_BIN_EXE_gone", &missing)], 42).unwrap(),
            None
        );
        assert_eq!(
            driver(vec![other, var("CARGO_BIN_EXE_player", &roundabout)], 42).unwrap(),
            Some(42)
        );
        let orphaned = driver(vec![var("CARGO_BIN_EXE_player", &exe)], LAUNCHD)
            .err()
            .unwrap();
        assert!(orphaned.to_string().contains("has exited"), "{orphaned}");
    }

    #[test]
    fn a_watched_exit_wakes_its_watcher_with_the_wait_status() {
        for (script, status) in [("read line; exit 0", 0), ("read line; exit 3", 3 << 8)] {
            let mut child = std::process::Command::new("/bin/sh")
                .args(["-c", script])
                .stdin(std::process::Stdio::piped())
                .spawn()
                .unwrap();
            let queue = watch_exit(child.id()).unwrap();
            drop(child.stdin.take());
            assert_eq!(wait_for_exit(&queue).unwrap(), status, "{script}");
            assert_eq!(child.wait().unwrap().code(), Some(status >> 8), "{script}");
        }
    }

    #[test]
    fn an_offscreen_window_has_one_live_frame_at_a_time() {
        let gpu = Gpu::new().unwrap();
        let window = Window::offscreen(dev(), 8., 8.).unwrap();
        let out = display::negotiate(None, aion_present::Preferences::default());
        window.configure(&gpu, &display::configuration(&out, 16, 16).unwrap());
        let ready = || -> Result<Drawable> {
            match window.acquire()? {
                Acquire::Ready(drawable) => Ok(drawable),
                _ => anyhow::bail!("an offscreen window always has a frame"),
            }
        };
        let first = ready().unwrap();
        let refused = ready().err().unwrap();
        assert!(refused.to_string().contains("still live"), "{refused}");
        drop(first);
        let second = ready().unwrap();
        assert!(ready().is_err());
        second.present(&gpu).unwrap();
        ready().unwrap().present(&gpu).unwrap();
        ready().unwrap();
    }

    #[test]
    fn a_layer_that_gives_no_drawable_says_why() {
        use objc2_metal::MTLTexture;
        let gpu = Gpu::new().unwrap();
        let layer = CAMetalLayer::new();
        layer.setAllowsNextDrawableTimeout(false);
        let refused = next_drawable(&layer).err().unwrap().to_string();
        assert_eq!(refused, "the layer gave no drawable: it has no device");
        layer.setDevice(Some(&gpu.device));
        let refused = next_drawable(&layer).err().unwrap().to_string();
        assert_eq!(
            refused,
            "the layer gave no drawable: its drawable size 0x0 is empty"
        );
        layer.setDrawableSize(CGSize::new(16., 16.));
        let drawable = next_drawable(&layer).unwrap();
        assert_eq!(
            (drawable.texture().width(), drawable.texture().height()),
            (16, 16)
        );
    }
}
