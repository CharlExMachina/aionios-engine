use crate::{
    Error, Lighting, Readback, Target, Vertex, diagnostics::Diagnostics, window::Endpoint,
};
use aion_present::{
    FrameTime,
    display::{Plan, Ticket, VSync},
};
use aion_vk_sys::*;
use commands::{Frame, Render};
use device::{Device, Owned};
use pipeline::Pipeline;
use resources::Buffer;
use std::{mem::size_of_val, ptr, time::Instant};
use swap::{Chain, Swap};

macro_rules! vk {
    ($table:expr, $name:ident) => {
        $table.$name.ok_or(Error::Missing(stringify!($name)))?
    };
}

mod commands;
mod device;
mod offscreen;
mod pipeline;
mod resources;
mod scene;
mod stage;
mod swap;

pub use offscreen::Offscreen;
pub use stage::SceneResources;
pub(crate) use stage::Stage;

const DEPTH_FORMAT: VkFormat = VkFormat::D32_SFLOAT;

fn check(result: VkResult, operation: &'static str) -> Result<(), Error> {
    match result {
        VkResult::SUCCESS => Ok(()),
        VkResult::ERROR_OUT_OF_DATE_KHR => Err(Error::OutOfDate),
        VkResult::ERROR_SURFACE_LOST_KHR => Err(Error::SurfaceLost),
        VkResult::ERROR_DEVICE_LOST => Err(Error::DeviceLost),
        other => Err(Error::Vulkan(operation, other.0)),
    }
}

fn enumerate<T: Copy + Default>(
    name: &'static str,
    mut get: impl FnMut(*mut u32, *mut T) -> VkResult,
) -> Result<Vec<T>, Error> {
    let mut count = 0;
    check(get(&mut count, ptr::null_mut()), name)?;
    if count == 0 {
        return Ok(Vec::new());
    }
    let mut entries = vec![T::default(); count as usize];
    check(get(&mut count, entries.as_mut_ptr()), name)?;
    entries.truncate(count as usize);
    Ok(entries)
}

#[derive(Debug)]
pub(crate) struct Configuration {
    pub size: (u32, u32),
    pub plan: Plan,
    pub name: String,
    pub timestamps: bool,
    pub present_fences: bool,
    pub transfer: bool,
}

#[derive(Debug)]
struct Acquired {
    index: u32,
    suboptimal: bool,
}

fn acquisition(result: VkResult, index: u32) -> Result<Option<Acquired>, Error> {
    let suboptimal = match result {
        VkResult::NOT_READY | VkResult::TIMEOUT => return Ok(None),
        VkResult::SUBOPTIMAL_KHR => true,
        other => {
            check(other, "vkAcquireNextImageKHR")?;
            false
        }
    };
    Ok(Some(Acquired { index, suboptimal }))
}

fn present_result(
    result: VkResult,
    suboptimal: bool,
    cancel: impl FnOnce(),
) -> Result<bool, Error> {
    match result {
        VkResult::SUCCESS => Ok(suboptimal),
        VkResult::SUBOPTIMAL_KHR => Ok(true),
        other => {
            cancel();
            check(other, "vkQueuePresentKHR").map(|()| suboptimal)
        }
    }
}

pub(crate) struct Submission {
    pub reconfigure: bool,
    pub readback: Option<Readback>,
    pub timing: Option<FrameTime>,
}

pub(crate) struct Renderer {
    chain: Chain,
    pipeline: Option<Pipeline>,
    vertices: Buffer,
    vertex_count: u32,
    lighting: Lighting,
    frames: [Frame; 2],
    current: usize,
    _commands: Owned<VkCommandPool>,
    diagnostics: Diagnostics,
    device: Device,
}

impl Renderer {
    pub fn new(
        endpoint: &Endpoint,
        vertices: &[Vertex],
        lighting: Lighting,
        diagnostics: Diagnostics,
    ) -> Result<Self, Error> {
        let device = Device::open(Some(endpoint))?;
        let commands = device.commands()?;
        let frames = [
            device.frame(commands.raw, diagnostics.dev)?,
            device.frame(commands.raw, diagnostics.dev)?,
        ];
        let mut mesh =
            device.host_buffer(size_of_val(vertices), VkBufferUsageFlags::VERTEX_BUFFER)?;
        mesh.write(vertices);
        Ok(Self {
            chain: Chain::new(&device)?,
            pipeline: None,
            vertices: mesh,
            vertex_count: vertices.len() as u32,
            lighting,
            frames,
            current: 0,
            _commands: commands,
            diagnostics,
            device,
        })
    }

    pub fn configure(&mut self, size: (u32, u32), request: VSync) -> Result<Configuration, Error> {
        let swap = self
            .chain
            .configure(&self.device, size, request, self.diagnostics)?;
        if self
            .pipeline
            .as_ref()
            .is_none_or(|p| p.format != swap.format)
        {
            self.pipeline = Some(self.device.pipeline(swap.format, self.lighting)?);
        }
        Ok(Configuration {
            size: (swap.extent.width, swap.extent.height),
            plan: swap.plan,
            name: self.device.name.clone(),
            timestamps: self.frames.iter().all(|f| f.timestamps.is_some()),
            present_fences: self.device.present_fences,
            transfer: swap.transfer,
        })
    }

    pub fn acquire(&mut self) -> Result<(bool, Option<u64>, Option<FrameTime>), Error> {
        let frame = &mut self.frames[self.current];
        self.device.wait(frame.submitted.raw)?;
        let timing = self.device.timing(frame)?;
        let sample = self.diagnostics.dev.map(|_| Instant::now());
        let available = self.chain.acquire(&self.device)?;
        let span = sample
            .filter(|_| available)
            .map(|start| start.elapsed().as_nanos() as u64);
        Ok((available, span, timing))
    }

    pub fn submit(
        &mut self,
        endpoint: &Endpoint,
        target: &Target,
        id: u64,
        ticket: Ticket,
    ) -> Result<Submission, Error> {
        let index = self
            .chain
            .acquired
            .as_ref()
            .expect("an acquired image")
            .index;
        let frame = &mut self.frames[self.current];
        let device = &self.device;
        let job = Render {
            pipeline: self.pipeline.as_ref().expect("configured pipeline"),
            swap: self.chain.swap.as_ref().expect("configured swapchain"),
            image_index: index as usize,
            vertices: self.vertices.buffer.raw,
            vertex_count: self.vertex_count,
        };
        device.record(frame, job, target)?;
        self.chain.submit(device, frame.cmd, frame.submitted.raw)?;
        if let Some(times) = &mut frame.timestamps {
            times.frame = Some(id);
        }
        let reconfigure = self.chain.present(device, endpoint, id, ticket)?;
        self.current = (self.current + 1) % 2;
        let mut timing = None;
        let readback = if let Some((dev, buffer)) = &frame.readback {
            device.wait(frame.submitted.raw)?;
            let swap = self.chain.swap.as_ref().expect("configured swapchain");
            let rgba = buffer.rgba(*dev, swap.format == VkFormat::B8G8R8A8_SRGB);
            timing = device.timing(frame)?;
            Some(Readback {
                frame: id,
                size: (swap.extent.width, swap.extent.height),
                rgba,
            })
        } else {
            None
        };
        Ok(Submission {
            reconfigure,
            readback,
            timing,
        })
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        let _ = self.chain.retire(&self.device);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capacity_signals_and_reconfiguration_have_distinct_outcomes() {
        for result in [VkResult::NOT_READY, VkResult::TIMEOUT] {
            assert!(acquisition(result, 0).unwrap().is_none());
        }
        for (result, suboptimal) in [(VkResult::SUCCESS, false), (VkResult::SUBOPTIMAL_KHR, true)] {
            let image = acquisition(result, 4).unwrap().unwrap();
            assert_eq!(image.index, 4);
            assert_eq!(image.suboptimal, suboptimal);
            for (present, refresh) in [
                (VkResult::SUCCESS, suboptimal),
                (VkResult::SUBOPTIMAL_KHR, true),
            ] {
                assert_eq!(
                    present_result(present, image.suboptimal, || panic!(
                        "cancelled a valid frame"
                    ))
                    .unwrap(),
                    refresh
                );
            }
        }
    }

    #[test]
    fn failed_presents_cancel_requests_and_preserve_the_cause() {
        for result in [
            VkResult::ERROR_DEVICE_LOST,
            VkResult::ERROR_SURFACE_LOST_KHR,
            VkResult::ERROR_OUT_OF_DATE_KHR,
        ] {
            let mut cancellations = 0;
            let error = present_result(result, true, || cancellations += 1).unwrap_err();
            assert_eq!(cancellations, 1);
            for e in [error, acquisition(result, 2).unwrap_err()] {
                assert!(matches!(
                    (result, e),
                    (VkResult::ERROR_DEVICE_LOST, Error::DeviceLost)
                        | (VkResult::ERROR_SURFACE_LOST_KHR, Error::SurfaceLost)
                        | (VkResult::ERROR_OUT_OF_DATE_KHR, Error::OutOfDate)
                ));
            }
        }
    }
}
