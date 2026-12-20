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

fn half(bits: u16) -> f32 {
    let sign = u32::from(bits & 0x8000) << 16;
    let exponent = u32::from((bits >> 10) & 0x1f);
    let mantissa = u32::from(bits & 0x3ff);
    let magnitude = match exponent {
        0 => (mantissa as f32 / 16_777_216.0).to_bits(),
        0x1f => 0x7f80_0000 | (mantissa << 13),
        _ => ((exponent + 112) << 23) | (mantissa << 13),
    };
    f32::from_bits(sign | magnitude)
}

fn resolved(bytes: &[u8]) -> Result<Vec<[f32; 4]>, Error> {
    let pixels: Vec<[f32; 4]> = bytes
        .as_chunks::<8>()
        .0
        .iter()
        .map(|texel| {
            let [r0, r1, g0, g1, b0, b1, a0, a1] = *texel;
            [[r0, r1], [g0, g1], [b0, b1], [a0, a1]].map(|h| half(u16::from_le_bytes(h)))
        })
        .collect();
    if pixels.as_flattened().iter().all(|c| c.is_finite()) {
        Ok(pixels)
    } else {
        Err(Error::Frame("The scene resolved to a nonfinite pixel"))
    }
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
        resolved(self.readback.mapped())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_floats_widen_exactly() {
        for (bits, value) in [
            (0x0000, 0.0),
            (0x3c00, 1.0),
            (0x4200, 3.0),
            (0x3800, 0.5),
            (0xc000, -2.0),
            (0x7bff, 65504.0),
            (0x0001, 1.0 / 16_777_216.0),
            (0x03ff, 1023.0 / 16_777_216.0),
            (0x7c00, f32::INFINITY),
        ] {
            assert_eq!(half(bits), value);
        }
        assert!(half(0x7e00).is_nan());
        assert_eq!(half(0x8000).to_bits(), (-0.0f32).to_bits());
    }

    #[test]
    fn resolved_scenes_with_nonfinite_pixels_are_rejected() {
        let texel = |bits: [u16; 4]| bits.map(u16::to_le_bytes).concat();
        let one = texel([0x3c00, 0x4200, 0x0000, 0x3c00]);
        assert_eq!(resolved(&one).unwrap(), [[1.0, 3.0, 0.0, 1.0]]);
        for bad in [0x7c00, 0xfc00, 0x7e00] {
            for channel in 0..4 {
                let mut bits = [0x3c00; 4];
                bits[channel] = bad;
                let bytes = [one.clone(), texel(bits)].concat();
                assert!(matches!(
                    resolved(&bytes),
                    Err(Error::Frame("The scene resolved to a nonfinite pixel"))
                ));
            }
        }
    }
}
