use super::super::{
    Device, Error, Owned, check,
    commands::{Access, COPY, FRESH, SAMPLED},
    resources::{Buffer, Image, range},
};
use aion_scene::Texture;
use aion_vk_sys::*;
use image::{ImageFormat, RgbaImage};
use std::ptr;

const FORMAT: VkFormat = VkFormat::R8G8B8A8_UNORM;
const UPLOAD: Access = (
    VkImageLayout::TRANSFER_DST_OPTIMAL,
    VkPipelineStageFlags::TRANSFER,
    VkAccessFlags::TRANSFER_WRITE,
);

pub(super) fn decode(index: usize, texture: &Texture<'_>) -> Result<RgbaImage, Error> {
    let (bytes, format) = match texture {
        Texture::Png(bytes) => (bytes, ImageFormat::Png),
        Texture::Jpeg(bytes) => (bytes, ImageFormat::Jpeg),
    };
    image::load_from_memory_with_format(bytes, format)
        .map(|image| image.into_rgba8())
        .map_err(|error| Error::Asset(format!("Invalid texture {index}: {error}")))
}

fn levels(width: u32, height: u32) -> u32 {
    u32::BITS - width.max(height).leading_zeros()
}

fn corner(width: u32, height: u32, level: u32) -> VkOffset3D {
    VkOffset3D {
        x: (width >> level).max(1) as i32,
        y: (height >> level).max(1) as i32,
        z: 1,
    }
}

fn layers(level: u32) -> VkImageSubresourceLayers {
    VkImageSubresourceLayers {
        aspectMask: VkImageAspectFlags::COLOR,
        mipLevel: level,
        layerCount: 1,
        ..Default::default()
    }
}

fn mips(base: u32, count: u32) -> VkImageSubresourceRange {
    VkImageSubresourceRange {
        baseMipLevel: base,
        levelCount: count,
        ..range(VkImageAspectFlags::COLOR)
    }
}

impl Device {
    pub fn sampler(&self) -> Result<Owned<VkSampler>, Error> {
        let info = VkSamplerCreateInfo {
            magFilter: VkFilter::LINEAR,
            minFilter: VkFilter::LINEAR,
            mipmapMode: VkSamplerMipmapMode::LINEAR,
            addressModeU: VkSamplerAddressMode::CLAMP_TO_EDGE,
            addressModeV: VkSamplerAddressMode::CLAMP_TO_EDGE,
            addressModeW: VkSamplerAddressMode::CLAMP_TO_EDGE,
            maxLod: VK_LOD_CLAMP_NONE,
            ..Default::default()
        };
        let mut sampler = VkSampler::null();
        check(
            unsafe {
                vk!(self.d, vkCreateSampler)(self.device.raw, &info, ptr::null(), &mut sampler)
            },
            "vkCreateSampler",
        )?;
        Ok(self.own(sampler, vk!(self.d, vkDestroySampler)))
    }

    pub fn textures(
        &self,
        cmd: VkCommandBuffer,
        images: &[RgbaImage],
    ) -> Result<(Vec<Image>, Buffer), Error> {
        let mut offsets = Vec::with_capacity(images.len());
        let mut bytes = 0;
        for (index, image) in images.iter().enumerate() {
            if image.width().max(image.height()) > self.max_dimension {
                return Err(Error::Asset(format!(
                    "Texture {index} exceeds the device image limit"
                )));
            }
            offsets.push(bytes);
            bytes += image.as_raw().len();
        }
        let mut staging = self.host_buffer(bytes, VkBufferUsageFlags::TRANSFER_SRC)?;
        let mut out = Vec::with_capacity(images.len());
        for (image, &offset) in images.iter().zip(&offsets) {
            staging.write_at(offset, image.as_raw());
            let (width, height) = image.dimensions();
            let count = levels(width, height);
            let texture = self.image(
                VkExtent2D { width, height },
                FORMAT,
                VkImageUsageFlags::TRANSFER_SRC
                    | VkImageUsageFlags::TRANSFER_DST
                    | VkImageUsageFlags::SAMPLED,
                VkSampleCountFlags::COUNT_1,
                count,
            )?;
            let handle = texture.image.raw;
            self.barrier(cmd, handle, mips(0, count), FRESH, UPLOAD)?;
            let copy = VkBufferImageCopy {
                bufferOffset: offset as u64,
                imageSubresource: layers(0),
                imageExtent: VkExtent3D {
                    width,
                    height,
                    depth: 1,
                },
                ..Default::default()
            };
            unsafe {
                vk!(self.d, vkCmdCopyBufferToImage)(
                    cmd,
                    staging.buffer.raw,
                    handle,
                    UPLOAD.0,
                    1,
                    &copy,
                )
            };
            for level in 1..count {
                self.barrier(cmd, handle, mips(level - 1, 1), UPLOAD, COPY)?;
                let blit = VkImageBlit {
                    srcSubresource: layers(level - 1),
                    srcOffsets: [VkOffset3D::default(), corner(width, height, level - 1)],
                    dstSubresource: layers(level),
                    dstOffsets: [VkOffset3D::default(), corner(width, height, level)],
                };
                unsafe {
                    vk!(self.d, vkCmdBlitImage)(
                        cmd,
                        handle,
                        COPY.0,
                        handle,
                        UPLOAD.0,
                        1,
                        &blit,
                        VkFilter::LINEAR,
                    )
                };
            }
            if count > 1 {
                self.barrier(cmd, handle, mips(0, count - 1), COPY, SAMPLED)?;
            }
            self.barrier(cmd, handle, mips(count - 1, 1), UPLOAD, SAMPLED)?;
            out.push(texture);
        }
        Ok((out, staging))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mip_chains_reach_one_texel_on_the_longer_side() {
        assert_eq!(levels(1, 1), 1);
        assert_eq!(levels(2, 1), 2);
        assert_eq!(levels(2048, 2048), 12);
        assert_eq!(levels(3, 640), 10);
        let last = corner(3, 640, 9);
        assert_eq!((last.x, last.y), (1, 1));
        assert_eq!((corner(3, 640, 1).x, corner(3, 640, 1).y), (1, 320));
    }

    #[test]
    fn textures_decode_without_color_conversion() {
        let mut png = Vec::new();
        let source = RgbaImage::from_raw(2, 1, vec![10, 20, 30, 40, 250, 128, 0, 255]).unwrap();
        source
            .write_to(&mut std::io::Cursor::new(&mut png), ImageFormat::Png)
            .unwrap();
        assert_eq!(decode(0, &Texture::Png(&png)).unwrap(), source);
        assert!(matches!(
            decode(3, &Texture::Jpeg(&png)),
            Err(Error::Asset(reason)) if reason.starts_with("Invalid texture 3")
        ));
    }
}
