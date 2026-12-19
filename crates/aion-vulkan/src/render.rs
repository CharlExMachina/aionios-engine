use crate::{Capture, Error, Lighting, Target, Vertex, diagnostics::Diagnostics, window::Endpoint};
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
use swap::Swap;

macro_rules! vk {
    ($table:expr, $name:ident) => {
        $table.$name.ok_or(Error::Missing(stringify!($name)))?
    };
}

mod commands;
mod device;
mod pipeline;
mod resources;
mod swap;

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

struct Acquired {
    index: u32,
    suboptimal: bool,
}

pub(crate) struct Submission {
    pub reconfigure: bool,
    pub capture: Option<Capture>,
    pub timing: Option<FrameTime>,
}

pub(crate) struct Renderer {
    swap: Option<Swap>,
    pipeline: Option<Pipeline>,
    vertices: Buffer,
    vertex_count: u32,
    lighting: Lighting,
    acquired: Option<Acquired>,
    available: Owned<VkFence>,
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
        let device = Device::open(endpoint)?;
        let commands = device.commands()?;
        let frames = [
            device.frame(commands.raw, diagnostics.dev)?,
            device.frame(commands.raw, diagnostics.dev)?,
        ];
        let mut mesh =
            device.host_buffer(size_of_val(vertices), VkBufferUsageFlags::VERTEX_BUFFER)?;
        mesh.write(vertices);
        Ok(Self {
            swap: None,
            pipeline: None,
            vertices: mesh,
            vertex_count: vertices.len() as u32,
            lighting,
            acquired: None,
            available: device.fence(VkFenceCreateFlags::empty())?,
            frames,
            current: 0,
            _commands: commands,
            diagnostics,
            device,
        })
    }

    fn retire(&mut self) -> Result<(), Error> {
        self.device.idle()?;
        if let Some(swap) = &mut self.swap {
            for attachment in &mut swap.attachments {
                attachment.retire(&self.device)?;
            }
        }
        self.acquired = None;
        Ok(())
    }

    pub fn configure(&mut self, size: (u32, u32), request: VSync) -> Result<Configuration, Error> {
        self.retire()?;
        let swap = self
            .device
            .swap(size, request, self.swap.take(), self.diagnostics)?;
        if self
            .pipeline
            .as_ref()
            .is_none_or(|p| p.format != swap.format)
        {
            self.pipeline = Some(self.device.pipeline(swap.format, self.lighting)?);
        }
        let config = Configuration {
            size: (swap.extent.width, swap.extent.height),
            plan: swap.plan,
            name: self.device.name.clone(),
            timestamps: self.frames.iter().all(|f| f.timestamps.is_some()),
            present_fences: self.device.present_fences,
            transfer: swap.transfer,
        };
        self.swap = Some(swap);
        Ok(config)
    }

    pub fn acquire(&mut self) -> Result<(bool, Option<u64>, Option<FrameTime>), Error> {
        let swap = self.swap.as_mut().expect("configured swapchain");
        let frame = &mut self.frames[self.current];
        self.device.wait(frame.submitted.raw)?;
        let timing = self.device.timing(frame)?;
        let sample = self.diagnostics.dev.map(|_| Instant::now());
        let mut index = 0;
        let result = unsafe {
            vk!(self.device.d, vkAcquireNextImageKHR)(
                self.device.device.raw,
                swap.handle.raw,
                0,
                VkSemaphore::null(),
                self.available.raw,
                &mut index,
            )
        };
        if result == VkResult::NOT_READY || result == VkResult::TIMEOUT {
            return Ok((false, None, timing));
        }
        let suboptimal = result == VkResult::SUBOPTIMAL_KHR;
        if !suboptimal {
            check(result, "vkAcquireNextImageKHR")?;
        }
        self.device.wait(self.available.raw)?;
        let span = sample.map(|start| start.elapsed().as_nanos() as u64);
        self.device.reset(self.available.raw)?;
        swap.attachments[index as usize].retire(&self.device)?;
        self.acquired = Some(Acquired { index, suboptimal });
        Ok((true, span, timing))
    }

    pub fn submit(
        &mut self,
        endpoint: &Endpoint,
        target: &Target,
        id: u64,
        ticket: Ticket,
    ) -> Result<Submission, Error> {
        let Acquired { index, suboptimal } = self.acquired.take().expect("an acquired image");
        let swap = self.swap.as_mut().expect("configured swapchain");
        let frame = &mut self.frames[self.current];
        let device = &self.device;
        let job = Render {
            pipeline: self.pipeline.as_ref().expect("configured pipeline"),
            swap,
            image_index: index as usize,
            vertices: self.vertices.buffer.raw,
            vertex_count: self.vertex_count,
        };
        device.record(frame, job, target)?;
        let attachment = &mut swap.attachments[index as usize];
        let submit = VkSubmitInfo {
            commandBufferCount: 1,
            pCommandBuffers: &frame.cmd,
            signalSemaphoreCount: 1,
            pSignalSemaphores: &attachment.done.raw,
            ..Default::default()
        };
        device.reset(frame.submitted.raw)?;
        check(
            unsafe { vk!(device.d, vkQueueSubmit)(device.queue, 1, &submit, frame.submitted.raw) },
            "vkQueueSubmit",
        )?;
        if let Some(times) = &mut frame.timestamps {
            times.frame = Some(id);
        }
        let mut present = VkPresentInfoKHR {
            waitSemaphoreCount: 1,
            pWaitSemaphores: &attachment.done.raw,
            swapchainCount: 1,
            pSwapchains: &swap.handle.raw,
            pImageIndices: &index,
            ..Default::default()
        };
        let mut fences = VkSwapchainPresentFenceInfoKHR::default();
        if let Some(fence) = &attachment.present {
            fences.swapchainCount = 1;
            fences.pFences = &fence.raw;
            present.pNext = ptr::from_ref(&fences).cast();
        }
        let queue_present = vk!(device.d, vkQueuePresentKHR);
        let requests = endpoint.arm(id, swap.plan.pacing.needs_callback().then_some(ticket));
        let result = unsafe { queue_present(device.queue, &present) };
        attachment.pending = attachment.present.is_some()
            && matches!(
                result,
                VkResult::SUCCESS
                    | VkResult::SUBOPTIMAL_KHR
                    | VkResult::ERROR_OUT_OF_DATE_KHR
                    | VkResult::ERROR_SURFACE_LOST_KHR
            );
        let reconfigure = suboptimal || result == VkResult::SUBOPTIMAL_KHR;
        if !matches!(result, VkResult::SUCCESS | VkResult::SUBOPTIMAL_KHR) {
            endpoint.cancel(requests);
            check(result, "vkQueuePresentKHR")?;
        }
        self.current = (self.current + 1) % 2;
        let mut timing = None;
        let capture = if let Some((dev, buffer)) = &frame.readback {
            device.wait(frame.submitted.raw)?;
            let rgba = buffer.rgba(*dev, swap.format == VkFormat::B8G8R8A8_SRGB);
            timing = device.timing(frame)?;
            Some(Capture {
                frame: id,
                size: (swap.extent.width, swap.extent.height),
                rgba,
            })
        } else {
            None
        };
        Ok(Submission {
            reconfigure,
            capture,
            timing,
        })
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        let _ = self.retire();
    }
}
