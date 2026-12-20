use super::{
    Device, Error, Owned,
    commands::{COLOR, COPY},
    resources::{Buffer, range},
    scene::{self, Scene, Sources, Target},
};
use aion_build::Dev;
use aion_scene::{Assets, Frame};
use aion_vk_sys::*;
use std::ptr;

pub struct Offscreen {
    scene: Scene,
    target: Target,
    readback: Buffer,
    cmd: VkCommandBuffer,
    done: Owned<VkFence>,
    _commands: Owned<VkCommandPool>,
    device: Device,
}

impl Offscreen {
    pub fn new(_: Dev, assets: &Assets<'_>, width: u32, height: u32) -> Result<Self, Error> {
        if width == 0 || height == 0 {
            return Err(Error::NoExtent);
        }
        let decoded = scene::decode(assets)?;
        let device = Device::open(None)?;
        if width.max(height) > device.max_dimension {
            return Err(Error::Capacity);
        }
        let commands = device.commands()?;
        let cmd = device.command_buffer(commands.raw)?;
        let done = device.fence(VkFenceCreateFlags::empty())?;
        let scene = Scene::new(&device, assets, decoded)?;
        let bytes = (width as usize)
            .checked_mul(height as usize)
            .and_then(|n| n.checked_mul(size_of::<[u16; 4]>()))
            .ok_or(Error::Capacity)?;
        Ok(Self {
            scene,
            target: Target::new(
                &device,
                VkExtent2D { width, height },
                VkImageUsageFlags::TRANSFER_SRC,
            )?,
            readback: device.readback(bytes)?,
            cmd,
            done,
            _commands: commands,
            device,
        })
    }

    pub fn draw(&mut self, frame: &Frame<'_>) -> Result<Vec<[f32; 4]>, Error> {
        let sources = self.scene.write(&self.device, frame)?;
        self.record(frame, &sources)?;
        self.device.run(self.cmd, self.done.raw)?;
        let extent = self.target.extent;
        aion_present::verify::linear_scene(self.readback.mapped(), extent.width, extent.height)
            .map_err(Error::Frame)
    }

    fn record(&self, frame: &Frame<'_>, sources: &Sources) -> Result<(), Error> {
        let device = &self.device;
        let cmd = self.cmd;
        let target = &self.target;
        let extent = target.extent;
        device.begin(cmd)?;
        self.scene.pass(device, cmd, frame, sources, target)?;
        device.barrier(
            cmd,
            target.resolve.image.raw,
            range(VkImageAspectFlags::COLOR),
            COLOR,
            COPY,
        )?;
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
            vk!(device.d, vkCmdCopyImageToBuffer)(
                cmd,
                target.resolve.image.raw,
                COPY.0,
                self.readback.buffer.raw,
                1,
                &copy,
            );
            vk!(device.d, vkCmdPipelineBarrier)(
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
        Ok(())
    }
}

impl Drop for Offscreen {
    fn drop(&mut self) {
        let _ = self.device.idle();
    }
}
