#![cfg(target_os = "linux")]

mod diagnostics;
mod live;
mod render;
mod scene;
mod schedule;
mod window;
mod worker;

use aion_build::Dev;
use aion_present::capability::feature;
use aion_present::display::{Display, DisplayStatus, DrawOutcome, Settings, TOGGLE_KEY, VSync};
use aion_present::{Capability, FrameTime, Want, WindowEvent};
use diagnostics::Diagnostics;
use schedule::Schedule;
use std::fmt;
use std::os::fd::{AsFd, BorrowedFd};
use window::Window;
use worker::{Command, Reply, Worker};

pub use diagnostics::{Metrics, PresentationInterval, Readback};
pub use live::SceneWindow;
pub use render::{Offscreen, SceneResources};
pub use scene::{Instance, Lighting, Material, Target, Vertex};
pub use window::{Button, HostEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Loss {
    Surface,
    Device,
}

impl Loss {
    fn of(error: &Error) -> Option<Self> {
        match error {
            Error::SurfaceLost => Some(Self::Surface),
            Error::DeviceLost => Some(Self::Device),
            _ => None,
        }
    }

    fn error(self) -> Error {
        match self {
            Self::Surface => Error::SurfaceLost,
            Self::Device => Error::DeviceLost,
        }
    }
}

#[derive(Debug)]
pub enum Error {
    Wayland(String),
    Loader(String),
    Vulkan(&'static str, i32),
    Missing(&'static str),
    NoDevice,
    NoMemoryType,
    NoColorFormat,
    NoExtent,
    OutOfDate,
    DeviceLost,
    SurfaceLost,
    InvalidMesh,
    Asset(String),
    Frame(&'static str),
    Capacity,
    Worker,
    Io(std::io::Error),
    ReadbackUnavailable(Dev),
    Probe(Dev),
}

impl From<std::io::Error> for Error {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Wayland(e) => write!(f, "Wayland: {e}"),
            Self::Loader(e) => write!(f, "Vulkan loader: {e}"),
            Self::Vulkan(name, code) => {
                write!(f, "{name} returned {:?}", aion_vk_sys::VkResult(*code))
            }
            Self::Missing(name) => write!(f, "Vulkan loader did not provide {name}"),
            Self::NoDevice => {
                f.write_str("no Vulkan 1.3 graphics device can present to this Wayland surface")
            }
            Self::NoMemoryType => f.write_str("no suitable Vulkan memory type"),
            Self::NoColorFormat => f.write_str("no supported sRGB surface format"),
            Self::NoExtent => f.write_str("the window has no drawable area"),
            Self::OutOfDate => f.write_str("the swapchain is out of date"),
            Self::DeviceLost => f.write_str("the graphics device was lost"),
            Self::SurfaceLost => f.write_str("the presentation surface was lost"),
            Self::InvalidMesh => f.write_str("expected a nonempty triangle list"),
            Self::Asset(reason) => f.write_str(reason),
            Self::Frame(reason) => f.write_str(reason),
            Self::Capacity => f.write_str("scene exceeds the frame buffer capacity"),
            Self::Worker => f.write_str("the Vulkan worker stopped"),
            Self::Io(e) => e.fmt(f),
            Self::ReadbackUnavailable(_) => f.write_str("the surface does not support readback"),
            Self::Probe(_) => f.write_str("unknown Vulkan probe"),
        }
    }
}

impl std::error::Error for Error {}

pub struct Host {
    worker: Worker,
    window: Window,
    schedule: Schedule,
    settings: Settings,
    size: (u32, u32),
    name: String,
    target: Target,
    diagnostics: Diagnostics,
    metrics: Metrics,
    readback: Option<Readback>,
}

fn surface(
    app_id: &str,
    title: &str,
    size: (u32, u32),
) -> Result<(Window, Schedule, Settings, Diagnostics), Error> {
    if size.0 == 0 || size.1 == 0 {
        return Err(Error::NoExtent);
    }
    if app_id.contains('\0') || title.contains('\0') {
        return Err(Error::Wayland("invalid application ID or title".into()));
    }
    let settings = Settings::open(app_id);
    let diagnostics = Diagnostics::open()?;
    let debug = diagnostics.dev.map(|dev| aion_build::title(dev, title));
    let window = Window::open(app_id, debug.as_deref().unwrap_or(title), size)?;
    let mut schedule = Schedule::new(settings.vsync());
    schedule.driver.set_visible(window.visible());
    Ok((window, schedule, settings, diagnostics))
}

fn toggles(input: &mut Vec<HostEvent>) -> usize {
    let mut presses = 0;
    input.retain(|event| match event {
        HostEvent::Window(WindowEvent::Key {
            key: TOGGLE_KEY,
            down,
            repeat,
            ..
        }) => {
            presses += usize::from(*down && !repeat);
            false
        }
        _ => true,
    });
    presses
}

fn optional(id: &str, selected: Option<&str>, reason: &str) -> Capability {
    let mut feature = Capability::new(id, Want::Preferred);
    if let Some(path) = selected {
        feature = feature.select(path);
    } else {
        feature.reasons.push(reason.to_owned());
    }
    feature
}

impl Host {
    pub fn open(
        app_id: &str,
        title: &str,
        size: (u32, u32),
        vertices: Vec<Vertex>,
        lighting: Lighting,
    ) -> Result<Self, Error> {
        if vertices.is_empty()
            || !vertices.len().is_multiple_of(3)
            || vertices.len() > u32::MAX as usize
        {
            return Err(Error::InvalidMesh);
        }
        let (window, schedule, settings, diagnostics) = surface(app_id, title, size)?;
        let worker = Worker::open(window.endpoint(), vertices, lighting, diagnostics)?;
        Ok(Self {
            worker,
            size: window.size(),
            window,
            schedule,
            settings,
            diagnostics,
            name: String::new(),
            target: Target::default(),
            metrics: Metrics::default(),
            readback: None,
        })
    }

    pub fn size(&self) -> (u32, u32) {
        self.size
    }
    pub fn focused(&self) -> bool {
        self.window.focused()
    }
    pub fn pointer_locked(&self) -> bool {
        self.window.pointer_locked()
    }
    pub fn can_lock_pointer(&self) -> bool {
        self.window.can_lock_pointer()
    }
    pub fn lock_pointer(&mut self, lock: bool) {
        self.window.lock_pointer(lock);
    }
    pub fn fullscreen(&self) -> bool {
        self.window.fullscreen()
    }
    pub fn set_fullscreen(&mut self, on: bool) {
        if self.window.fullscreen() != on {
            self.window.set_fullscreen(on);
            self.schedule.driver.invalidate();
        }
    }
    pub fn device_name(&self) -> &str {
        &self.name
    }
    pub fn warning(&self) -> Option<&str> {
        self.settings.warning()
    }
    pub fn metrics(&self, _: Dev) -> &Metrics {
        &self.metrics
    }
    pub fn take_readback(&mut self, _: Dev) -> Option<Readback> {
        self.readback.take()
    }

    fn start(&mut self) -> Result<(), Error> {
        if let Some(step) = self.schedule.next(self.window.size()) {
            self.worker.send(Command::Step(step))?;
        }
        Ok(())
    }

    fn timing(&mut self, timing: Option<FrameTime>) {
        if let Some(gpu) = timing {
            self.diagnostics.trace(|_| eprintln!("GPU {gpu:?}"));
            self.metrics.gpu = Some(gpu);
        }
    }

    fn report(&mut self, config: render::Configuration) {
        self.metrics.configured();
        self.size = config.size;
        if self.name != config.name
            && let Some(dev) = self.diagnostics.dev
        {
            eprintln!("{}", aion_build::label(dev, &config.name));
        }
        self.name = config.name;
        let driver = &mut self.schedule.driver;
        let timing = match self.window.clock() {
            Some(1) => optional(feature::PRESENT_TIMING, Some("wp_presentation"), ""),
            Some(_) => {
                let mut record = optional(
                    feature::PRESENT_TIMING,
                    None,
                    "The compositor clock differs from CLOCK_MONOTONIC. Absolute presentation timestamps are unavailable.",
                );
                record.selected = Some("wp_presentation".into());
                record
            }
            None => optional(
                feature::PRESENT_TIMING,
                None,
                "The compositor does not expose presentation feedback.",
            ),
        };
        driver.record(timing);
        driver.record(optional(
            "relative_pointer",
            self.window.can_lock_pointer().then_some("locked"),
            "A relative pointer and lock are unavailable. Motion is limited to the window.",
        ));
        driver.record(optional(
            "present_fences",
            config.present_fences.then_some("swapchain_maintenance1"),
            "Presentation fences are unavailable. Reacquiring a presented image retires earlier chains.",
        ));
        if self.diagnostics.dev.is_some() {
            driver.record(optional(
                feature::GPU_TIMESTAMPS,
                config.timestamps.then_some("timestamp_query"),
                "GPU timestamps are unavailable.",
            ));
            driver.record(optional(
                "readback",
                config.transfer.then_some("transfer_src"),
                "The surface does not allow readback.",
            ));
        }
        self.diagnostics.trace(|_| {
            eprintln!(
                "Vulkan display {:?} {}x{} {:?}",
                self.name,
                self.size.0,
                self.size.1,
                driver.status()
            )
        });
    }

    fn receive(&mut self, events: &mut Vec<HostEvent>) -> Result<(), Error> {
        let Some(reply) = self.worker.receive()? else {
            return Ok(());
        };
        match reply {
            Reply::Configured(config) => {
                if self.schedule.configured(config.plan) {
                    self.report(config);
                    events.push(HostEvent::DisplayChanged);
                }
            }
            Reply::Image {
                available,
                span,
                timing,
            } => {
                self.timing(timing);
                if !available && self.diagnostics.dev.is_some() {
                    self.metrics.unavailable += 1;
                    self.diagnostics.trace(|_| {
                        eprintln!(
                            "Vulkan image unavailable count={}",
                            self.metrics.unavailable
                        )
                    });
                }
                self.schedule.capacity(available, span);
            }
            Reply::Submitted(reply, target) => {
                self.target = target;
                if self.diagnostics.dev.is_some() {
                    self.metrics.submitted += 1;
                    self.diagnostics.trace(|_| {
                        eprintln!(
                            "Vulkan submitted frame={} count={}",
                            self.schedule.latest, self.metrics.submitted
                        )
                    });
                    self.timing(reply.timing);
                    if reply.readback.is_some() {
                        self.readback = reply.readback;
                    }
                }
                self.schedule.retire(reply.reconfigure);
            }
            Reply::Dormant => self.schedule.dormant(),
            Reply::Reconfigure => self.schedule.retire(true),
            Reply::Lost(error) => {
                let loss = if matches!(error, Error::DeviceLost) {
                    Loss::Device
                } else {
                    Loss::Surface
                };
                events.push(HostEvent::Lost(loss));
                self.schedule.retire(true);
            }
        }
        Ok(())
    }

    pub fn wait(&mut self, external: Option<BorrowedFd<'_>>) -> Result<Vec<HostEvent>, Error> {
        self.start()?;
        let wake: Vec<_> = [self.worker.wake.as_fd()]
            .into_iter()
            .chain(external)
            .collect();
        let mut events = self.window.pump(&wake, !self.schedule.ready())?;
        if events.changed {
            self.schedule.driver.set_visible(self.window.visible());
            self.schedule.driver.invalidate();
        }
        for _ in 0..toggles(&mut events.input) {
            self.set_vsync(self.status().requested.toggled());
        }
        self.receive(&mut events.input)?;
        for callback in events.callbacks {
            self.schedule.callback(callback);
        }
        for window::Feedback { time, sample_ns } in events.feedback {
            let current = !time.discarded && self.schedule.shown(time.frame, time.refresh_ns);
            if let Some(dev) = self.diagnostics.dev {
                if current {
                    self.metrics
                        .shown(dev, time.frame, self.window.clock(), sample_ns);
                    if let Some(interval) = self.metrics.interval {
                        self.diagnostics.trace(|_| eprintln!("Vulkan {interval:?}"));
                    }
                }
                if time.discarded {
                    self.metrics.discarded += 1;
                } else {
                    self.metrics.displayed += 1;
                }
                self.diagnostics.trace(|_| {
                    eprintln!(
                        "Vulkan feedback {time:?} discarded={}",
                        self.metrics.discarded
                    )
                });
                self.metrics.feedback = Some(time);
            }
        }
        Ok(events.input)
    }
}

impl Display for Host {
    type Target = Target;
    type Error = Error;

    fn set_vsync(&mut self, value: VSync) {
        self.settings.set_vsync(value);
        self.schedule.driver.set_vsync(value);
    }

    fn status(&self) -> &DisplayStatus {
        self.schedule.driver.status()
    }

    fn request_redraw(&mut self) {
        self.schedule.driver.request_redraw();
    }

    fn draw_if_ready(
        &mut self,
        encode: impl FnOnce(&mut Target) -> Result<(), Error>,
    ) -> Result<DrawOutcome, Error> {
        if !self.schedule.driver.needs_redraw() {
            return Ok(DrawOutcome::Idle);
        }
        self.start()?;
        if !self.schedule.ready() {
            return Ok(DrawOutcome::Deferred);
        }
        if let Err(error) = encode(&mut self.target) {
            self.target.reset();
            self.schedule.retire(true);
            self.start()?;
            return Err(error);
        }
        let (id, span) = self.schedule.submit();
        if let Some(ns) = span {
            self.metrics.acquire_ns = Some((id, ns));
            self.diagnostics
                .trace(|_| eprintln!("Vulkan acquire frame={id} span_ns={ns}"));
        }
        self.worker.send(Command::Submit(
            std::mem::take(&mut self.target),
            id,
            self.schedule.driver.ticket(),
        ))?;
        Ok(DrawOutcome::Submitted)
    }
}
