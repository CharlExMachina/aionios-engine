use aion_present::{Key, PointerPhase, Timed, WindowEvent};
use anyhow::{Result, ensure};
use objc2::{MainThreadMarker, MainThreadOnly, rc::Retained};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSEvent, NSEventMask,
    NSEventModifierFlags, NSEventType, NSScreen, NSView, NSWindow, NSWindowStyleMask,
};
use objc2_core_foundation::{CFRetained, CFString};
use objc2_foundation::{NSDate, NSDefaultRunLoopMode, NSPoint, NSRect, NSSize, NSString};
use objc2_quartz_core::CAMetalLayer;
use wgpu as gpu;

use crate::{keycode, modifiers::Modifiers};

pub fn host_time_us() -> u64 {
    (objc2_foundation::NSProcessInfo::processInfo().systemUptime() * 1e6).round() as u64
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

#[derive(Clone, Debug, Default)]
pub struct LayerState {
    pub wants_edr: bool,
    pub pixel_format: u64,
    pub colorspace: Option<String>,
    pub contents_scale: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ScreenEdr {
    pub current: f64,
    pub potential: f64,
    pub reference: f64,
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

fn surface_retaining_layer(
    instance: &gpu::Instance,
    layer: &CAMetalLayer,
) -> Result<gpu::Surface<'static>> {
    let target = gpu::SurfaceTargetUnsafe::CoreAnimationLayer(
        (layer as *const CAMetalLayer).cast_mut().cast(),
    );
    Ok(unsafe { instance.create_surface_unsafe(target) }?)
}

impl Window {
    pub fn open(title: &str, width: f64, height: f64) -> Result<Self> {
        let mtm = MainThreadMarker::new()
            .ok_or_else(|| anyhow::anyhow!("AppKit requires the main thread"))?;
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
        app.finishLaunching();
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
            open: true,
            focused: false,
            modifiers: Modifiers::default(),
        })
    }

    pub fn surface(&self, instance: &gpu::Instance) -> Result<gpu::Surface<'static>> {
        surface_retaining_layer(instance, &self.layer)
    }

    pub fn layer(&self) -> &CAMetalLayer {
        &self.layer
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

    pub fn is_open(&self) -> bool {
        self.open && (self.window.isVisible() || self.hidden())
    }

    pub fn hidden(&self) -> bool {
        self.window.isMiniaturized() || self.app.isHidden()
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
    use crate::{device, display};
    use aion_present::Preferences;

    #[test]
    fn surface_outlives_every_other_reference_to_its_layer() {
        let instance = device::instance();
        let layer = CAMetalLayer::new();
        let surface = surface_retaining_layer(&instance, &layer).unwrap();
        drop(layer);
        let gpu = pollster::block_on(device::Gpu::new(instance, Some(&surface))).unwrap();
        let out = display::negotiate(&surface, &gpu.adapter, Preferences::default());
        assert!(out.readable);
        surface.configure(&gpu.device, &display::configuration(&out, 8, 8));
        assert_eq!(
            out.reasons,
            ["display reports no EDR headroom"],
            "a layer outside any window has no screen"
        );
    }
}
