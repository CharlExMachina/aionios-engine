use super::watch::watching;
use super::{Art, Canvas, Pipelines, SceneResources};
use aion_metal::device::Gpu;
use aion_metal::display::{self, Output};
use aion_metal::present::PresentPass;
use aion_metal::window::{Player, Window};
use aion_present::display::{Display, DrawOutcome};
use aion_present::verify::Overlay;
use aion_present::{Preferences, WindowEvent};
use aion_scene::{Assets, Frame};
use anyhow::{Context, Result, ensure};
use std::os::fd::BorrowedFd;
use std::rc::Rc;

pub(crate) struct SceneWindow {
    player: Player,
    window: Window,
    pass: PresentPass,
    canvas: Canvas,
    size: (u32, u32),
    pipelines: Pipelines,
    gpu: Rc<Gpu>,
}

fn configure(window: &Window, gpu: &Gpu) -> Result<(Output, (u32, u32))> {
    let output = display::negotiate(window.screen_edr(), Preferences::default());
    let (width, height) = window.pixels();
    window.configure(gpu, &display::configuration(&output, width, height)?);
    Ok((output, (width, height)))
}

fn canvas(gpu: &Gpu, (width, height): (u32, u32)) -> Result<Canvas> {
    Canvas::new(gpu, width, height)
        .with_context(|| format!("The {width}x{height} window does not fit this GPU"))
}

impl SceneWindow {
    pub(crate) fn open(app_id: &str, title: &str, size: (u32, u32)) -> Result<Self> {
        let debug = aion_build::dev().map(|dev| aion_build::title(dev, title));
        let window = Window::open(
            debug.as_deref().unwrap_or(title),
            f64::from(size.0),
            f64::from(size.1),
        )?;
        let gpu = Rc::new(Gpu::new()?);
        let (output, size) = configure(&window, &gpu)?;
        let pass = PresentPass::new(&gpu, &output)?;
        let canvas = canvas(&gpu, size)?;
        let pipelines = Pipelines::new(&gpu)?;
        let player = window.player(app_id, &gpu)?;
        Ok(Self {
            player,
            window,
            pass,
            canvas,
            size,
            pipelines,
            gpu,
        })
    }

    pub(crate) fn prepare(&mut self, assets: &Assets<'_>) -> Result<SceneResources> {
        if self.device_lost() {
            let gpu = self.player.replace_gpu()?;
            let (output, size) = configure(&self.window, &gpu)?;
            self.pass = PresentPass::new(&gpu, &output)?;
            self.pipelines = Pipelines::new(&gpu)?;
            self.canvas = canvas(&gpu, size)?;
            self.gpu = gpu;
            self.size = size;
        }
        let art = Art::decode(assets)?;
        SceneResources::new(&self.gpu, assets, art)
    }

    pub(crate) fn wait(&mut self, external: Option<BorrowedFd<'_>>) -> Result<Vec<WindowEvent>> {
        ensure!(!self.player.device_lost(), "The Metal device disconnected");
        self.player.request_redraw();
        let waker = self.player.waker();
        watching(external, move || waker.wake(), || self.player.wait())??;
        let mut events = Vec::new();
        self.window.poll(|timed| events.push(timed.event));
        if self.window.display_changed() {
            self.reconfigure()?;
        }
        Ok(events)
    }

    pub(crate) fn device_lost(&self) -> bool {
        self.player.device_lost()
    }

    pub(crate) fn ready(&self) -> bool {
        self.player.ready()
    }

    pub(crate) fn size(&self) -> (u32, u32) {
        self.size
    }

    pub(crate) fn last_submission(&self, dev: aion_build::Dev) -> u64 {
        self.player
            .report(dev)
            .expect("development window")
            .last_submission
    }

    pub(crate) fn feedback(
        &mut self,
        dev: aion_build::Dev,
    ) -> impl Iterator<Item = aion_present::PresentTime> {
        self.player
            .report(dev)
            .and_then(|r| r.last_feedback)
            .into_iter()
    }

    pub(crate) fn present(
        &mut self,
        resource: &mut SceneResources,
        frame: &Frame<'_>,
    ) -> Result<bool> {
        let Self {
            player,
            pass,
            canvas,
            pipelines,
            gpu,
            ..
        } = self;
        let outcome = player.draw_if_ready(|target| {
            let mut encoder = resource.encode(gpu, pipelines, canvas, frame)?;
            pass.draw(&mut encoder, target, &canvas.resolve, None, None)?;
            gpu.submit(encoder)?;
            Ok(())
        })?;
        Ok(outcome == DrawOutcome::Submitted)
    }

    fn reconfigure(&mut self) -> Result<()> {
        let (output, size) = configure(&self.window, &self.gpu)?;
        if output.format == self.pass.format() {
            self.pass.configure(&self.gpu, &output, Overlay::None)?;
        } else {
            self.pass = PresentPass::new(&self.gpu, &output)?;
        }
        if size != self.size {
            self.canvas = canvas(&self.gpu, size)?;
            self.size = size;
        }
        Ok(())
    }
}
