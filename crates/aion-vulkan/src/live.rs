use crate::diagnostics::Diagnostics;
use crate::render::{SceneResources, Stage};
use crate::schedule::{Schedule, Step};
use crate::window::Window;
use crate::{Error, HostEvent, Loss, Readback, surface, toggles};
use aion_build::Dev;
use aion_present::display::Settings;
use aion_present::{PresentTime, WindowEvent};
use aion_scene::{Assets, Frame};
use std::os::fd::BorrowedFd;

pub struct SceneWindow {
    stage: Result<Stage, Loss>,
    window: Window,
    schedule: Schedule,
    settings: Settings,
    diagnostics: Diagnostics,
    size: (u32, u32),
    capture: Option<Dev>,
    readback: Option<Readback>,
    feedback: Vec<PresentTime>,
}

impl SceneWindow {
    pub fn open(app_id: &str, title: &str, size: (u32, u32)) -> Result<Self, Error> {
        let (window, schedule, settings, diagnostics) = surface(app_id, title, size)?;
        Ok(Self {
            stage: Ok(Stage::open(window.endpoint(), diagnostics)?),
            size: window.size(),
            window,
            schedule,
            settings,
            diagnostics,
            capture: None,
            readback: None,
            feedback: Vec::new(),
        })
    }

    pub fn prepare(&mut self, assets: &Assets<'_>) -> Result<SceneResources, Error> {
        if self.stage.is_err() {
            self.stage = Ok(Stage::open(self.window.endpoint(), self.diagnostics)?);
        }
        self.stage
            .as_ref()
            .map_err(|loss| loss.error())?
            .prepare(assets)
    }

    pub fn wait(&mut self, external: Option<BorrowedFd<'_>>) -> Result<Vec<WindowEvent>, Error> {
        let settled = self.start()?;
        let wake: Vec<_> = external.into_iter().collect();
        let mut events = self.window.pump(&wake, settled && !self.ready())?;
        if events.changed {
            self.schedule.driver.set_visible(self.window.visible());
            self.schedule.driver.invalidate();
        }
        for _ in 0..toggles(&mut events.input) {
            let value = self.schedule.driver.status().requested.toggled();
            self.settings.set_vsync(value);
            self.schedule.driver.set_vsync(value);
        }
        for callback in events.callbacks {
            self.schedule.callback(callback);
        }
        self.feedback.clear();
        for feedback in events.feedback {
            let time = feedback.time;
            if !time.discarded {
                self.schedule.shown(time.frame, time.refresh_ns);
            }
            if self.diagnostics.dev.is_some() {
                self.feedback.push(time);
            }
        }
        Ok(events
            .input
            .into_iter()
            .filter_map(|event| match event {
                HostEvent::Window(event) => Some(event),
                _ => None,
            })
            .collect())
    }

    pub fn ready(&self) -> bool {
        self.stage.is_ok() && self.schedule.ready()
    }

    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    pub fn present(
        &mut self,
        resources: &mut SceneResources,
        frame: &Frame<'_>,
    ) -> Result<bool, Error> {
        let stage = self.stage.as_mut().map_err(|loss| loss.error())?;
        if !stage.holds(resources) {
            return Err(Error::DeviceLost);
        }
        if !self.schedule.ready() {
            return Ok(false);
        }
        let sources = match stage.write(resources, frame) {
            Ok(sources) => sources,
            Err(error) if Loss::of(&error).is_some() => return self.fault(error).map(|()| false),
            Err(error) => return Err(error),
        };
        let (id, _) = self.schedule.submit();
        let ticket = self.schedule.driver.ticket();
        match stage.show(resources, frame, &sources, id, ticket, self.capture.take()) {
            Ok((reconfigure, readback)) => {
                self.schedule.retire(reconfigure);
                self.schedule.driver.request_redraw();
                if readback.is_some() {
                    self.readback = readback;
                }
                Ok(true)
            }
            Err(error) => self.fault(error).map(|()| true),
        }
    }

    pub fn last_submission(&self, _: Dev) -> u64 {
        self.schedule.latest
    }

    pub fn feedback(&mut self, _: Dev) -> impl Iterator<Item = PresentTime> + '_ {
        self.feedback.drain(..)
    }

    pub fn readback(&mut self, dev: Dev) {
        self.capture = Some(dev);
    }

    pub fn take_readback(&mut self, _: Dev) -> Option<Readback> {
        self.readback.take()
    }

    fn start(&mut self) -> Result<bool, Error> {
        while let Ok(stage) = &mut self.stage
            && let Some(step) = self.schedule.next(self.window.size())
        {
            let result = match step {
                Step::Configure(size, request) => {
                    stage.configure(size, request).map(|(plan, size)| {
                        if self.schedule.configured(plan) {
                            self.size = size;
                        }
                    })
                }
                Step::Acquire(ticket, attempt) => stage
                    .acquire(ticket, attempt)
                    .map(|available| self.schedule.capacity(available, None)),
            };
            match result {
                Ok(()) => {}
                Err(Error::NoExtent) => self.schedule.dormant(),
                Err(error) => {
                    self.fault(error)?;
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }

    fn fault(&mut self, error: Error) -> Result<(), Error> {
        self.schedule.retire(true);
        if let Some(loss) = Loss::of(&error) {
            self.stage = Err(loss);
            return Err(error);
        }
        match error {
            Error::OutOfDate => Ok(()),
            error => Err(error),
        }
    }
}
