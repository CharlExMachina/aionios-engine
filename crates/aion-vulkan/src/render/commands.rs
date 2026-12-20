use super::{
    Device, Error, Owned, Pipeline, Swap, check,
    resources::{Buffer, range},
};
use crate::{Instance, Target, scene::MAX_INSTANCES};
use aion_build::Dev;
use aion_present::{FrameTime, frames};
use aion_vk_sys::*;
use std::{mem::size_of_val, ptr};

pub(super) struct Timestamps {
    pool: Owned<VkQueryPool>,
    period: f64,
    pub frame: Option<u64>,
}

pub(super) struct Frame {
    pub cmd: VkCommandBuffer,
    pub submitted: Owned<VkFence>,
    pub instances: Buffer,
    pub timestamps: Option<Timestamps>,
    pub readback: Option<(Dev, Buffer)>,
}

pub(super) struct Render<'a> {
    pub pipeline: &'a Pipeline,
    pub swap: &'a Swap,
    pub image_index: usize,
    pub vertices: VkBuffer,
    pub vertex_count: u32,
}

pub(super) type Access = (VkImageLayout, VkPipelineStageFlags, VkAccessFlags);

pub(super) const FRESH: Access = (
    VkImageLayout::UNDEFINED,
    VkPipelineStageFlags::TOP_OF_PIPE,
    VkAccessFlags::empty(),
);

pub(super) const COLOR: Access = (
    VkImageLayout::COLOR_ATTACHMENT_OPTIMAL,
    VkPipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
    VkAccessFlags::COLOR_ATTACHMENT_WRITE,
);
pub(super) const COPY: Access = (
    VkImageLayout::TRANSFER_SRC_OPTIMAL,
    VkPipelineStageFlags::TRANSFER,
    VkAccessFlags::TRANSFER_READ,
);
pub(super) const SAMPLED: Access = (
    VkImageLayout::SHADER_READ_ONLY_OPTIMAL,
    VkPipelineStageFlags::FRAGMENT_SHADER,
    VkAccessFlags::SHADER_READ,
);
const PRESENT: Access = (
    VkImageLayout::PRESENT_SRC_KHR,
    VkPipelineStageFlags::BOTTOM_OF_PIPE,
    VkAccessFlags::empty(),
);

impl Device {
    pub fn commands(&self) -> Result<Owned<VkCommandPool>, Error> {
        let info = VkCommandPoolCreateInfo {
            flags: VkCommandPoolCreateFlags::RESET_COMMAND_BUFFER,
            queueFamilyIndex: self.family,
            ..Default::default()
        };
        let mut pool = VkCommandPool::null();
        check(
            unsafe {
                vk!(self.d, vkCreateCommandPool)(self.device.raw, &info, ptr::null(), &mut pool)
            },
            "vkCreateCommandPool",
        )?;
        Ok(self.own(pool, vk!(self.d, vkDestroyCommandPool)))
    }

    fn timestamps(&self, _: Dev, period: f64) -> Result<Timestamps, Error> {
        let info = VkQueryPoolCreateInfo {
            queryType: VkQueryType::TIMESTAMP,
            queryCount: 2,
            ..Default::default()
        };
        let mut pool = VkQueryPool::null();
        check(
            unsafe {
                vk!(self.d, vkCreateQueryPool)(self.device.raw, &info, ptr::null(), &mut pool)
            },
            "vkCreateQueryPool",
        )?;
        Ok(Timestamps {
            pool: self.own(pool, vk!(self.d, vkDestroyQueryPool)),
            period,
            frame: None,
        })
    }

    pub fn command_buffer(&self, pool: VkCommandPool) -> Result<VkCommandBuffer, Error> {
        let info = VkCommandBufferAllocateInfo {
            commandPool: pool,
            level: VkCommandBufferLevel::PRIMARY,
            commandBufferCount: 1,
            ..Default::default()
        };
        let mut cmd = VkCommandBuffer::null();
        check(
            unsafe { vk!(self.d, vkAllocateCommandBuffers)(self.device.raw, &info, &mut cmd) },
            "vkAllocateCommandBuffers",
        )?;
        Ok(cmd)
    }

    pub fn frame(&self, pool: VkCommandPool, dev: Option<Dev>) -> Result<Frame, Error> {
        let cmd = self.command_buffer(pool)?;
        let submitted = self.fence(VkFenceCreateFlags::SIGNALED)?;
        let instances = self.host_buffer(
            MAX_INSTANCES * size_of::<Instance>(),
            VkBufferUsageFlags::VERTEX_BUFFER,
        )?;
        let timestamps = dev
            .zip(self.timestamp_period)
            .and_then(|(dev, period)| self.timestamps(dev, period).ok());
        Ok(Frame {
            cmd,
            submitted,
            instances,
            timestamps,
            readback: None,
        })
    }

    pub fn timing(&self, frame: &mut Frame) -> Result<Option<FrameTime>, Error> {
        let Some(timestamps) = frame.timestamps.as_mut() else {
            return Ok(None);
        };
        let Some(id) = timestamps.frame.take() else {
            return Ok(None);
        };
        let mut ticks = [0u64; 2];
        let result = unsafe {
            vk!(self.d, vkGetQueryPoolResults)(
                self.device.raw,
                timestamps.pool.raw,
                0,
                2,
                size_of_val(&ticks),
                ticks.as_mut_ptr().cast(),
                size_of::<u64>() as u64,
                VkQueryResultFlags::RESULT_64,
            )
        };
        if result == VkResult::ERROR_DEVICE_LOST {
            return Err(Error::DeviceLost);
        }
        let bytes = ticks.map(u64::to_le_bytes);
        Ok(Some(frames::decode(
            id,
            &["scene"],
            bytes.as_flattened(),
            timestamps.period,
            result == VkResult::SUCCESS,
        )))
    }

    pub fn barrier(
        &self,
        cmd: VkCommandBuffer,
        image: VkImage,
        subresource: VkImageSubresourceRange,
        from: Access,
        to: Access,
    ) -> Result<(), Error> {
        let barrier = VkImageMemoryBarrier {
            srcAccessMask: from.2,
            dstAccessMask: to.2,
            oldLayout: from.0,
            newLayout: to.0,
            srcQueueFamilyIndex: VK_QUEUE_FAMILY_IGNORED,
            dstQueueFamilyIndex: VK_QUEUE_FAMILY_IGNORED,
            image,
            subresourceRange: subresource,
            ..Default::default()
        };
        unsafe {
            vk!(self.d, vkCmdPipelineBarrier)(
                cmd,
                from.1,
                to.1,
                VkDependencyFlags::empty(),
                0,
                ptr::null(),
                0,
                ptr::null(),
                1,
                &barrier,
            )
        };
        Ok(())
    }

    pub fn record(&self, frame: &mut Frame, job: Render<'_>, target: &Target) -> Result<(), Error> {
        let cmd = frame.cmd;
        let attachment = &job.swap.attachments[job.image_index];
        let extent = job.swap.extent;
        let image = attachment.image;
        let clear = target.clear;
        frame.instances.write(&target.instances);
        frame.readback = if let Some(dev) = target.readback {
            if !job.swap.transfer {
                return Err(Error::ReadbackUnavailable(dev));
            }
            let bytes = (extent.width as usize)
                .checked_mul(extent.height as usize)
                .and_then(|n| n.checked_mul(4))
                .ok_or(Error::Capacity)?;
            Some((
                dev,
                self.host_buffer(bytes, VkBufferUsageFlags::TRANSFER_DST)?,
            ))
        } else {
            None
        };
        let begin = VkCommandBufferBeginInfo {
            flags: VkCommandBufferUsageFlags::ONE_TIME_SUBMIT,
            ..Default::default()
        };
        check(
            unsafe { vk!(self.d, vkResetCommandBuffer)(cmd, VkCommandBufferResetFlags::empty()) },
            "vkResetCommandBuffer",
        )?;
        check(
            unsafe { vk!(self.d, vkBeginCommandBuffer)(cmd, &begin) },
            "vkBeginCommandBuffer",
        )?;
        if let Some(times) = &frame.timestamps {
            unsafe {
                vk!(self.d, vkCmdResetQueryPool)(cmd, times.pool.raw, 0, 2);
                vk!(self.d, vkCmdWriteTimestamp)(
                    cmd,
                    VkPipelineStageFlags::TOP_OF_PIPE,
                    times.pool.raw,
                    0,
                );
            }
        }
        self.barrier(
            cmd,
            image,
            range(VkImageAspectFlags::COLOR),
            (
                VkImageLayout::UNDEFINED,
                VkPipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
                VkAccessFlags::empty(),
            ),
            COLOR,
        )?;
        let depth_tests =
            VkPipelineStageFlags::EARLY_FRAGMENT_TESTS | VkPipelineStageFlags::LATE_FRAGMENT_TESTS;
        self.barrier(
            cmd,
            job.swap.depth.image.raw,
            range(VkImageAspectFlags::DEPTH),
            (
                VkImageLayout::UNDEFINED,
                depth_tests,
                VkAccessFlags::DEPTH_STENCIL_ATTACHMENT_WRITE,
            ),
            (
                VkImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
                depth_tests,
                VkAccessFlags::DEPTH_STENCIL_ATTACHMENT_READ
                    | VkAccessFlags::DEPTH_STENCIL_ATTACHMENT_WRITE,
            ),
        )?;
        let mut clear_color = VkClearValue::default();
        clear_color.color.float32 = [clear[0], clear[1], clear[2], 1.0];
        let mut clear_depth = VkClearValue::default();
        clear_depth.depthStencil = VkClearDepthStencilValue {
            depth: 1.0,
            stencil: 0,
        };
        let color_attachment = VkRenderingAttachmentInfo {
            imageView: attachment.color.raw,
            imageLayout: VkImageLayout::COLOR_ATTACHMENT_OPTIMAL,
            loadOp: VkAttachmentLoadOp::CLEAR,
            storeOp: VkAttachmentStoreOp::STORE,
            clearValue: clear_color,
            ..Default::default()
        };
        let depth_attachment = VkRenderingAttachmentInfo {
            imageView: job.swap.depth.view.raw,
            imageLayout: VkImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
            loadOp: VkAttachmentLoadOp::CLEAR,
            storeOp: VkAttachmentStoreOp::DONT_CARE,
            clearValue: clear_depth,
            ..Default::default()
        };
        let rendering = VkRenderingInfo {
            renderArea: VkRect2D {
                offset: VkOffset2D { x: 0, y: 0 },
                extent,
            },
            layerCount: 1,
            colorAttachmentCount: 1,
            pColorAttachments: &color_attachment,
            pDepthAttachment: &depth_attachment,
            ..Default::default()
        };
        let viewport = VkViewport {
            x: 0.0,
            y: extent.height as f32,
            width: extent.width as f32,
            height: -(extent.height as f32),
            minDepth: 0.0,
            maxDepth: 1.0,
        };
        let scissor = VkRect2D {
            offset: VkOffset2D { x: 0, y: 0 },
            extent,
        };
        unsafe {
            vk!(self.d, vkCmdBeginRendering)(cmd, &rendering);
            vk!(self.d, vkCmdSetViewport)(cmd, 0, 1, &viewport);
            vk!(self.d, vkCmdSetScissor)(cmd, 0, 1, &scissor);
            vk!(self.d, vkCmdBindPipeline)(
                cmd,
                VkPipelineBindPoint::GRAPHICS,
                job.pipeline.pipeline.raw,
            );
            let buffers = [job.vertices, frame.instances.buffer.raw];
            let offsets = [0u64, 0u64];
            vk!(self.d, vkCmdBindVertexBuffers)(cmd, 0, 2, buffers.as_ptr(), offsets.as_ptr());
        }
        for draw in &target.draws {
            let constants = draw.material.constants();
            unsafe {
                vk!(self.d, vkCmdPushConstants)(
                    cmd,
                    job.pipeline.layout.raw,
                    VkShaderStageFlags::VERTEX | VkShaderStageFlags::FRAGMENT,
                    0,
                    size_of_val(&constants) as u32,
                    constants.as_ptr().cast(),
                );
                vk!(self.d, vkCmdDraw)(cmd, job.vertex_count, draw.count, 0, draw.first);
            }
        }
        unsafe { vk!(self.d, vkCmdEndRendering)(cmd) };
        if let Some(times) = &frame.timestamps {
            unsafe {
                vk!(self.d, vkCmdWriteTimestamp)(
                    cmd,
                    VkPipelineStageFlags::BOTTOM_OF_PIPE,
                    times.pool.raw,
                    1,
                )
            };
        }
        self.release(
            cmd,
            image,
            extent,
            frame.readback.as_ref().map(|(_, buffer)| buffer),
        )
    }

    pub fn release(
        &self,
        cmd: VkCommandBuffer,
        image: VkImage,
        extent: VkExtent2D,
        readback: Option<&Buffer>,
    ) -> Result<(), Error> {
        let last = if let Some(buffer) = readback {
            self.barrier(cmd, image, range(VkImageAspectFlags::COLOR), COLOR, COPY)?;
            let copy = VkBufferImageCopy {
                imageSubresource: VkImageSubresourceLayers {
                    aspectMask: VkImageAspectFlags::COLOR,
                    layerCount: 1,
                    ..Default::default()
                },
                imageExtent: VkExtent3D {
                    width: extent.width,
                    height: extent.height,
                    depth: 1,
                },
                ..Default::default()
            };
            let host = VkMemoryBarrier {
                srcAccessMask: VkAccessFlags::TRANSFER_WRITE,
                dstAccessMask: VkAccessFlags::HOST_READ,
                ..Default::default()
            };
            unsafe {
                vk!(self.d, vkCmdCopyImageToBuffer)(
                    cmd,
                    image,
                    COPY.0,
                    buffer.buffer.raw,
                    1,
                    &copy,
                );
                vk!(self.d, vkCmdPipelineBarrier)(
                    cmd,
                    VkPipelineStageFlags::TRANSFER,
                    VkPipelineStageFlags::HOST,
                    VkDependencyFlags::empty(),
                    1,
                    &host,
                    0,
                    ptr::null(),
                    0,
                    ptr::null(),
                );
            }
            COPY
        } else {
            COLOR
        };
        self.barrier(cmd, image, range(VkImageAspectFlags::COLOR), last, PRESENT)?;
        check(
            unsafe { vk!(self.d, vkEndCommandBuffer)(cmd) },
            "vkEndCommandBuffer",
        )
    }
}
