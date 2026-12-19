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
use swap::{Retired, Swap};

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
    swap: Option<Swap>,
    retired: Vec<Retired>,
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
            retired: Vec::new(),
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
            .swap(size, request, self.swap.as_ref(), self.diagnostics)?;
        if let Some(previous) = self.swap.take().and_then(Swap::retire) {
            self.retired.push(previous);
        }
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
        let Some(acquired) = acquisition(result, index)? else {
            return Ok((false, None, timing));
        };
        self.device.wait(self.available.raw)?;
        let span = sample.map(|start| start.elapsed().as_nanos() as u64);
        self.device.reset(self.available.raw)?;
        let attachment = &mut swap.attachments[index as usize];
        if attachment.pending {
            attachment.retire(&self.device)?;
            attachment.pending = false;
            self.retired.clear();
        }
        self.acquired = Some(acquired);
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
        attachment.pending = matches!(
            result,
            VkResult::SUCCESS
                | VkResult::SUBOPTIMAL_KHR
                | VkResult::ERROR_OUT_OF_DATE_KHR
                | VkResult::ERROR_SURFACE_LOST_KHR
        );
        let reconfigure = present_result(result, suboptimal, || endpoint.cancel(requests))?;
        self.current = (self.current + 1) % 2;
        let mut timing = None;
        let readback = if let Some((dev, buffer)) = &frame.readback {
            device.wait(frame.submitted.raw)?;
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
        let _ = self.retire();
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
