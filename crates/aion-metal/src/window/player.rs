mod events;
mod feedback;
mod link;
mod queue;
mod removal;

use super::*;
use aion_present::display::{
    Display, DisplayStatus, DrawOutcome, Driver, Offers, Path, Settings, VSync, resolve,
};
use feedback::Feedback;
use link::Link;
use objc2_metal::MTLTexture;
use queue::Queue;
use removal::Removal;

pub(super) use events::ViewEvents;
pub use feedback::FrameReport;

pub struct Player {
    host: Rc<Host>,
    gpu: Rc<Gpu>,
    settings: Option<Settings>,
    driver: Driver,
    revision: u64,
    link: Option<Link>,
    queue: Queue,
    removal: Option<Removal>,
    feedback: aion_build::Slot<Feedback>,
}

impl Window {
    pub fn player(&self, app_id: &str, gpu: &Rc<Gpu>) -> Result<Player> {
        ensure!(self.is_open(), "player requires an open window");
        let mut feedback = aion_build::Slot::default();
        let (settings, removal) = match &*self.0 {
            Host::Screen(s) => {
                ensure!(
                    !s.view_events.attached(),
                    "a player already owns this window"
                );
                let removal = Removal::watch(gpu)?;
                let settings = Settings::open(app_id);
                s.view_events.set(Some(VSync::Off));
                if let Some(dev) = aion_build::dev() {
                    feedback.put(dev, Feedback::default());
                }
                (Some(settings), Some(removal))
            }
            Host::Offscreen(_) => (None, None),
        };
        let requested = settings.as_ref().map_or(VSync::Off, Settings::vsync);
        let mut driver = Driver::new(requested);
        if settings.is_none() {
            driver.apply(
                resolve(
                    VSync::Off,
                    &Offers::Metal {
                        display_link: false,
                    },
                ),
                None,
            );
        }
        Ok(Player {
            host: self.0.clone(),
            gpu: gpu.clone(),
            settings,
            driver,
            revision: 0,
            link: None,
            queue: Queue::new(),
            removal,
            feedback,
        })
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.link = None;
        if let Host::Screen(s) = &*self.host {
            s.view_events.set(None);
            s.layer.setDisplaySyncEnabled(false);
            if objc2::available!(macos = 11.0) {
                s.window.setSubtitle(ns_string!(""));
            }
        }
    }
}

fn refresh(screen: &Screen) -> Option<u64> {
    if objc2::available!(macos = 12.0) {
        let display = screen.window.screen()?;
        let min = display.minimumRefreshInterval();
        if min > 0.0 && min == display.maximumRefreshInterval() {
            return Some((min * 1e9).round() as u64);
        }
    }
    None
}

impl Player {
    pub fn report(&self, _: Dev) -> Option<FrameReport> {
        self.feedback.get().map(Feedback::report)
    }

    pub fn warning(&self) -> Option<&str> {
        self.settings.as_ref().and_then(Settings::warning)
    }

    pub fn device_lost(&self) -> bool {
        self.removal.as_ref().is_some_and(Removal::lost)
    }

    pub fn replace_gpu(&mut self) -> Result<Rc<Gpu>> {
        ensure!(self.device_lost(), "Metal device is still attached");
        self.link = None;
        self.queue = Queue::new();
        self.driver.invalidate();
        let gpu = Rc::new(self.gpu.replacement()?);
        let removal = Removal::watch(&gpu)?;
        ensure!(!removal.lost(), "replacement Metal device disconnected");
        self.removal = Some(removal);
        self.gpu = gpu.clone();
        Ok(gpu)
    }

    pub fn wait(&mut self) -> Result<()> {
        let Host::Screen(s) = &*self.host else {
            return Ok(());
        };
        objc2::rc::autoreleasepool(|_| {
            if next_pending_event(&s.app, false).is_some()
                || self.removal.as_ref().is_some_and(Removal::lost)
                || !s.is_open()
                || s.terminator.pending()
                || self.revision != s.view_events.revision()
            {
                return Ok(());
            }
            if self.driver.needs_redraw()
                && self.queue.poll()?
                && (self.driver.status().pending || self.link.as_ref().is_none_or(Link::ready))
            {
                return Ok(());
            }
            wait_for_input();
            Ok(())
        })
    }

    fn configure(&mut self, s: &Screen) {
        let requested = self.status().requested;
        let plan = resolve(
            requested,
            &Offers::Metal {
                display_link: objc2::available!(macos = 14.0),
            },
        );
        self.link = None;
        s.layer.setDisplaySyncEnabled(requested.enabled());
        s.view_events.set(Some(requested));
        if plan.path == Path::DisplayLink {
            self.link = Some(Link::start(s));
        }
        self.driver.apply(plan, refresh(s));
        if objc2::available!(macos = 11.0) {
            let mut label = format!("F8 · VSync {requested:?}");
            for notice in [plan.reason, self.warning()].into_iter().flatten() {
                label.push_str(" · ");
                label.push_str(notice);
            }
            s.window.setSubtitle(&NSString::from_str(&label));
        }
    }

    fn update(&mut self, s: &Screen) -> Result<bool> {
        if s.view_events.toggled() {
            self.set_vsync(self.status().requested.toggled());
        }
        if s.view_events.revision() != self.revision {
            self.revision = s.view_events.revision();
            self.driver.invalidate();
        }
        let (w, h) = s.points();
        let visible = s.is_open() && !s.occluded() && !s.hidden() && w > 0. && h > 0.;
        self.driver.set_visible(visible);
        if !visible {
            self.link = None;
            self.driver.invalidate();
            return Ok(false);
        }
        if !self.queue.poll()? {
            return Ok(false);
        }
        if self.status().pending {
            self.link = None;
            self.queue.take(self.driver.ticket())?;
            self.configure(s);
        }
        Ok(self.driver.needs_redraw())
    }

    fn frame(&mut self, s: &Screen) -> Result<Option<(Drawable, Option<u64>)>> {
        let (format, owner) = s
            .format
            .get()
            .ok_or_else(|| anyhow::anyhow!("configure the window before drawing"))?;
        self.gpu.owns(owner)?;
        let ticket = self.driver.ticket();
        let (raw, acquire_ns) = if let Some(link) = &self.link {
            let Some(drawable) = link.take(ticket) else {
                return Ok(None);
            };
            if !self.driver.grant(ticket) {
                return Ok(None);
            }
            (drawable, None)
        } else {
            let Some((drawable, ns)) = self.queue.take(ticket)? else {
                self.queue.start(&s.layer, ticket);
                return Ok(None);
            };
            (drawable, Some(ns))
        };
        let texture = raw.texture();
        let size = s.layer.drawableSize();
        if texture.pixelFormat() != format.metal()
            || texture.width() != size.width as usize
            || texture.height() != size.height as usize
        {
            self.driver.invalidate();
            return Ok(None);
        }
        Ok(Some((Drawable::layer(raw, format, owner), acquire_ns)))
    }

    fn try_draw(&mut self, encode: impl FnOnce(&mut Frame) -> Result<()>) -> Result<DrawOutcome> {
        let host = self.host.clone();
        let (mut drawable, acquire_ns) = match &*host {
            Host::Screen(s) => {
                if !self.update(s)? {
                    return Ok(if self.driver.needs_redraw() {
                        DrawOutcome::Deferred
                    } else {
                        DrawOutcome::Idle
                    });
                }
                let Some(frame) = self.frame(s)? else {
                    return Ok(DrawOutcome::Deferred);
                };
                frame
            }
            Host::Offscreen(o) => {
                if !self.driver.ready() {
                    return Ok(DrawOutcome::Idle);
                }
                let Acquire::Ready(frame) = o.acquire()? else {
                    unreachable!()
                };
                (frame, None)
            }
        };
        let Some(id) = self.driver.begin() else {
            return Ok(DrawOutcome::Deferred);
        };
        if let Err(error) = encode(&mut drawable.frame) {
            self.driver.defer();
            return Err(error);
        }
        if self.device_lost() {
            self.driver.invalidate();
            return Ok(DrawOutcome::Deferred);
        }
        if let Host::Screen(s) = &*host
            && (!s.is_open() || s.view_events.revision() != self.revision)
        {
            self.driver.invalidate();
            return Ok(DrawOutcome::Deferred);
        }
        if let (Shown::Layer(raw), Some(feedback)) = (&drawable.shown, self.feedback.get()) {
            feedback.observe(
                raw,
                id.get(),
                self.status().active.as_ref().and_then(|a| a.refresh_ns),
            );
        }
        drawable.present(&self.gpu)?;
        if let Some(feedback) = self.feedback.get() {
            feedback.submitted(acquire_ns);
        }
        Ok(DrawOutcome::Submitted)
    }
}

impl Display for Player {
    type Target = Frame;
    type Error = anyhow::Error;

    fn set_vsync(&mut self, value: VSync) {
        if let Some(settings) = &mut self.settings {
            settings.set_vsync(value);
            self.driver.set_vsync(value);
        }
    }

    fn status(&self) -> &DisplayStatus {
        self.driver.status()
    }

    fn request_redraw(&mut self) {
        self.driver.request_redraw();
    }

    fn draw_if_ready(
        &mut self,
        encode: impl FnOnce(&mut Frame) -> Result<()>,
    ) -> Result<DrawOutcome> {
        if self.device_lost() {
            return Ok(DrawOutcome::Deferred);
        }
        let result = self.try_draw(encode);
        if self.device_lost() {
            return Ok(DrawOutcome::Deferred);
        }
        result
    }
}
