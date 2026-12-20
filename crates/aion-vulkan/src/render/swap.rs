use super::{
    Acquired, DEPTH_FORMAT, Device, Error, Owned, acquisition, check, enumerate, present_result,
    resources::{Image, range},
};
use crate::{diagnostics::Diagnostics, window::Endpoint};
use aion_present::display::{Offers, Path, Plan, Ticket, VSync, resolve};
use aion_vk_sys::*;
use std::ptr;

pub(super) struct Attachment {
    pub image: VkImage,
    pub color: Owned<VkImageView>,
    pub done: Owned<VkSemaphore>,
    pub present: Option<Owned<VkFence>>,
    pub pending: bool,
}

impl Attachment {
    pub fn retire(&mut self, device: &Device) -> Result<(), Error> {
        if self.pending
            && let Some(fence) = &self.present
        {
            device.wait(fence.raw)?;
            device.reset(fence.raw)?;
            self.pending = false;
        }
        Ok(())
    }
}

pub(super) struct Retired {
    _waits: Vec<Owned<VkSemaphore>>,
    _chain: Owned<VkSwapchainKHR>,
}

pub(super) struct Swap {
    pub extent: VkExtent2D,
    pub attachments: Vec<Attachment>,
    pub depth: Image,
    pub plan: Plan,
    pub format: VkFormat,
    pub transfer: bool,
    pub handle: Owned<VkSwapchainKHR>,
}

impl Swap {
    pub fn retire(self) -> Option<Retired> {
        let waits = self
            .attachments
            .into_iter()
            .filter(|attachment| attachment.pending)
            .map(|attachment| attachment.done)
            .collect::<Vec<_>>();
        (!waits.is_empty()).then_some(Retired {
            _waits: waits,
            _chain: self.handle,
        })
    }
}

pub(super) struct Chain {
    pub swap: Option<Swap>,
    retired: Vec<Retired>,
    pub acquired: Option<Acquired>,
    available: Owned<VkFence>,
}

impl Chain {
    pub fn new(device: &Device) -> Result<Self, Error> {
        Ok(Self {
            swap: None,
            retired: Vec::new(),
            acquired: None,
            available: device.fence(VkFenceCreateFlags::empty())?,
        })
    }

    pub fn retire(&mut self, device: &Device) -> Result<(), Error> {
        device.idle()?;
        if let Some(swap) = &mut self.swap {
            for attachment in &mut swap.attachments {
                attachment.retire(device)?;
            }
        }
        self.acquired = None;
        Ok(())
    }

    pub fn configure(
        &mut self,
        device: &Device,
        size: (u32, u32),
        request: VSync,
        diagnostics: Diagnostics,
    ) -> Result<&Swap, Error> {
        self.retire(device)?;
        let swap = device.swap(size, request, self.swap.as_ref(), diagnostics)?;
        if let Some(previous) = self.swap.take().and_then(Swap::retire) {
            self.retired.push(previous);
        }
        Ok(self.swap.insert(swap))
    }

    pub fn acquire(&mut self, device: &Device) -> Result<bool, Error> {
        let swap = self.swap.as_mut().expect("configured swapchain");
        let mut index = 0;
        let result = unsafe {
            vk!(device.d, vkAcquireNextImageKHR)(
                device.device.raw,
                swap.handle.raw,
                0,
                VkSemaphore::null(),
                self.available.raw,
                &mut index,
            )
        };
        let Some(acquired) = acquisition(result, index)? else {
            return Ok(false);
        };
        device.wait(self.available.raw)?;
        device.reset(self.available.raw)?;
        let attachment = &mut swap.attachments[index as usize];
        if attachment.pending {
            attachment.retire(device)?;
            attachment.pending = false;
            self.retired.clear();
        }
        self.acquired = Some(acquired);
        Ok(true)
    }

    pub fn submit(
        &self,
        device: &Device,
        cmd: VkCommandBuffer,
        fence: VkFence,
    ) -> Result<(), Error> {
        let swap = self.swap.as_ref().expect("configured swapchain");
        let index = self.acquired.as_ref().expect("an acquired image").index;
        let submit = VkSubmitInfo {
            commandBufferCount: 1,
            pCommandBuffers: &cmd,
            signalSemaphoreCount: 1,
            pSignalSemaphores: &swap.attachments[index as usize].done.raw,
            ..Default::default()
        };
        device.reset(fence)?;
        check(
            unsafe { vk!(device.d, vkQueueSubmit)(device.queue, 1, &submit, fence) },
            "vkQueueSubmit",
        )
    }

    pub fn present(
        &mut self,
        device: &Device,
        endpoint: &Endpoint,
        id: u64,
        ticket: Ticket,
    ) -> Result<bool, Error> {
        let Acquired { index, suboptimal } = self.acquired.take().expect("an acquired image");
        let swap = self.swap.as_mut().expect("configured swapchain");
        let attachment = &mut swap.attachments[index as usize];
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
        present_result(result, suboptimal, || endpoint.cancel(requests))
    }
}

fn format(formats: &[VkSurfaceFormatKHR]) -> Result<VkFormat, Error> {
    formats
        .iter()
        .find_map(|f| {
            if f.colorSpace == VkColorSpaceKHR::SRGB_NONLINEAR {
                match f.format {
                    VkFormat::B8G8R8A8_SRGB | VkFormat::R8G8B8A8_SRGB => Some(f.format),
                    VkFormat::UNDEFINED => Some(VkFormat::B8G8R8A8_SRGB),
                    _ => None,
                }
            } else {
                None
            }
        })
        .ok_or(Error::NoColorFormat)
}

fn dimensions(
    caps: &VkSurfaceCapabilitiesKHR,
    (width, height): (u32, u32),
) -> Result<VkExtent2D, Error> {
    let extent = if caps.currentExtent.width != u32::MAX {
        caps.currentExtent
    } else {
        VkExtent2D {
            width: width.clamp(caps.minImageExtent.width, caps.maxImageExtent.width),
            height: height.clamp(caps.minImageExtent.height, caps.maxImageExtent.height),
        }
    };
    if width == 0 || height == 0 || extent.width == 0 || extent.height == 0 {
        return Err(Error::NoExtent);
    }
    Ok(extent)
}

fn presentation(request: VSync, modes: &[VkPresentModeKHR], diagnostics: Diagnostics) -> Plan {
    let offers = Offers::Wayland {
        immediate: modes.contains(&VkPresentModeKHR::IMMEDIATE),
        mailbox: modes.contains(&VkPresentModeKHR::MAILBOX),
        callbacks: true,
    };
    diagnostics.plan(resolve(request, &offers))
}

impl Device {
    pub fn swap(
        &self,
        size: (u32, u32),
        request: VSync,
        old: Option<&Swap>,
        diagnostics: Diagnostics,
    ) -> Result<Swap, Error> {
        let surface = self.surface.as_ref().expect("a window surface").raw;
        let physical = self.physical;
        let formats = vk!(self.i, vkGetPhysicalDeviceSurfaceFormatsKHR);
        let formats = enumerate("vkGetPhysicalDeviceSurfaceFormatsKHR", |n, out| unsafe {
            formats(physical, surface, n, out)
        })?;
        let format = format(&formats)?;
        let modes = vk!(self.i, vkGetPhysicalDeviceSurfacePresentModesKHR);
        let modes = enumerate(
            "vkGetPhysicalDeviceSurfacePresentModesKHR",
            |n, out| unsafe { modes(physical, surface, n, out) },
        )?;
        let plan = presentation(request, &modes, diagnostics);
        let mode = match plan.path {
            Path::Immediate => VkPresentModeKHR::IMMEDIATE,
            Path::Mailbox => VkPresentModeKHR::MAILBOX,
            Path::Fifo => VkPresentModeKHR::FIFO,
            _ => unreachable!("Wayland plan"),
        };
        let mut caps = VkSurfaceCapabilitiesKHR::default();
        check(
            unsafe {
                vk!(self.i, vkGetPhysicalDeviceSurfaceCapabilitiesKHR)(physical, surface, &mut caps)
            },
            "vkGetPhysicalDeviceSurfaceCapabilitiesKHR",
        )?;
        let extent = dimensions(&caps, size)?;
        let mut image_count = caps.minImageCount + 1;
        if caps.maxImageCount != 0 {
            image_count = image_count.min(caps.maxImageCount);
        }
        let transfer = diagnostics.dev.is_some()
            && caps
                .supportedUsageFlags
                .contains(VkImageUsageFlags::TRANSFER_SRC);
        let mut usage = VkImageUsageFlags::COLOR_ATTACHMENT;
        if transfer {
            usage |= VkImageUsageFlags::TRANSFER_SRC;
        }
        let alpha = [
            VkCompositeAlphaFlagsKHR::OPAQUE,
            VkCompositeAlphaFlagsKHR::PRE_MULTIPLIED,
            VkCompositeAlphaFlagsKHR::POST_MULTIPLIED,
            VkCompositeAlphaFlagsKHR::INHERIT,
        ]
        .into_iter()
        .find(|&f| caps.supportedCompositeAlpha.contains(f))
        .ok_or(Error::NoColorFormat)?;
        let info = VkSwapchainCreateInfoKHR {
            surface,
            minImageCount: image_count,
            imageFormat: format,
            imageColorSpace: VkColorSpaceKHR::SRGB_NONLINEAR,
            imageExtent: extent,
            imageArrayLayers: 1,
            imageUsage: usage,
            imageSharingMode: VkSharingMode::EXCLUSIVE,
            preTransform: caps.currentTransform,
            compositeAlpha: alpha,
            presentMode: mode,
            clipped: if transfer { VK_FALSE } else { VK_TRUE },
            oldSwapchain: old.map(|s| s.handle.raw).unwrap_or_default(),
            ..Default::default()
        };
        let mut handle = VkSwapchainKHR::null();
        let device = self.device.raw;
        check(
            unsafe { vk!(self.d, vkCreateSwapchainKHR)(device, &info, ptr::null(), &mut handle) },
            "vkCreateSwapchainKHR",
        )?;
        let chain = self.own(handle, vk!(self.d, vkDestroySwapchainKHR));
        let images = vk!(self.d, vkGetSwapchainImagesKHR);
        let images = enumerate("vkGetSwapchainImagesKHR", |n, out| unsafe {
            images(device, handle, n, out)
        })?;
        let mut attachments = Vec::with_capacity(images.len());
        for image in images {
            attachments.push(Attachment {
                image,
                color: self.view(image, format, range(VkImageAspectFlags::COLOR))?,
                done: self.semaphore()?,
                present: self
                    .present_fences
                    .then(|| self.fence(VkFenceCreateFlags::empty()))
                    .transpose()?,
                pending: false,
            });
        }
        let depth = self.image(
            extent,
            DEPTH_FORMAT,
            VkImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
            VkSampleCountFlags::COUNT_1,
            1,
        )?;
        Ok(Swap {
            extent,
            attachments,
            depth,
            plan,
            format,
            transfer,
            handle: chain,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aion_present::display::Pacing;

    #[test]
    fn advertisements_are_rechecked_and_fifo_does_not_mask_mailbox() {
        let diagnostics = Diagnostics::default();
        let mut modes = vec![VkPresentModeKHR::FIFO];
        assert_eq!(
            presentation(VSync::Off, &modes, diagnostics).path,
            Path::Fifo
        );
        assert_eq!(
            presentation(VSync::On, &modes, diagnostics).pacing,
            Pacing::Backpressure
        );
        modes.push(VkPresentModeKHR::MAILBOX);
        let off = presentation(VSync::Off, &modes, diagnostics);
        assert_eq!((off.path, off.pacing), (Path::Mailbox, Pacing::OnDemand));
        modes.push(VkPresentModeKHR::IMMEDIATE);
        assert_eq!(
            presentation(VSync::Off, &modes, diagnostics).path,
            Path::Immediate
        );
        let on = presentation(VSync::On, &modes, diagnostics);
        assert_eq!(
            (on.path, on.pacing),
            (Path::Mailbox, Pacing::DisplayCallback)
        );
    }

    #[test]
    fn zero_extents_suspend_and_format_negotiation_preserves_srgb() {
        let mut caps = VkSurfaceCapabilitiesKHR::default();
        assert!(matches!(
            dimensions(&caps, (800, 400)),
            Err(Error::NoExtent)
        ));
        caps.currentExtent.width = u32::MAX;
        caps.maxImageExtent = VkExtent2D {
            width: 700,
            height: 500,
        };
        assert!(dimensions(&caps, (0, 400)).is_err());
        assert_eq!(dimensions(&caps, (800, 400)).unwrap().width, 700);
        let mut entry = VkSurfaceFormatKHR {
            format: VkFormat::B8G8R8A8_UNORM,
            ..Default::default()
        };
        assert!(format(&[entry]).is_err());
        entry.format = VkFormat::R8G8B8A8_SRGB;
        assert_eq!(format(&[entry]).unwrap(), entry.format);
    }
}
