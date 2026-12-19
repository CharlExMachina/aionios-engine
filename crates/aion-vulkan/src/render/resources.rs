use super::{DEPTH_FORMAT, Device, Error, Owned, check};
use aion_build::Dev;
use aion_vk_sys::*;
use std::{mem::size_of_val, ptr};

pub(super) struct Buffer {
    pub buffer: Owned<VkBuffer>,
    _memory: Owned<VkDeviceMemory>,
    mapped: *mut u8,
    bytes: usize,
}

impl Buffer {
    pub fn write<T: Copy>(&mut self, src: &[T]) {
        let size = size_of_val(src);
        assert!(size <= self.bytes);
        unsafe { ptr::copy_nonoverlapping(src.as_ptr().cast(), self.mapped, size) };
    }

    pub fn rgba(&self, _: Dev, bgra: bool) -> Vec<[u8; 4]> {
        let pixels =
            unsafe { std::slice::from_raw_parts(self.mapped.cast::<[u8; 4]>(), self.bytes / 4) };
        let mut out = pixels.to_owned();
        if bgra {
            for pixel in &mut out {
                pixel.swap(0, 2);
            }
        }
        out
    }
}

pub(super) struct Depth {
    pub view: Owned<VkImageView>,
    pub image: Owned<VkImage>,
    _memory: Owned<VkDeviceMemory>,
}

impl Device {
    fn memory(
        &self,
        req: VkMemoryRequirements,
        flags: VkMemoryPropertyFlags,
    ) -> Result<Owned<VkDeviceMemory>, Error> {
        let index = (0..self.memory.memoryTypeCount)
            .find(|&i| {
                req.memoryTypeBits & (1 << i) != 0
                    && self.memory.memoryTypes[i as usize]
                        .propertyFlags
                        .contains(flags)
            })
            .ok_or(Error::NoMemoryType)?;
        let alloc = VkMemoryAllocateInfo {
            allocationSize: req.size,
            memoryTypeIndex: index,
            ..Default::default()
        };
        let mut memory = VkDeviceMemory::null();
        check(
            unsafe {
                vk!(self.d, vkAllocateMemory)(self.device.raw, &alloc, ptr::null(), &mut memory)
            },
            "vkAllocateMemory",
        )?;
        Ok(self.own(memory, vk!(self.d, vkFreeMemory)))
    }

    pub fn host_buffer(&self, bytes: usize, usage: VkBufferUsageFlags) -> Result<Buffer, Error> {
        let info = VkBufferCreateInfo {
            size: bytes as u64,
            usage,
            sharingMode: VkSharingMode::EXCLUSIVE,
            ..Default::default()
        };
        let mut buffer = VkBuffer::null();
        check(
            unsafe {
                vk!(self.d, vkCreateBuffer)(self.device.raw, &info, ptr::null(), &mut buffer)
            },
            "vkCreateBuffer",
        )?;
        let buffer = self.own(buffer, vk!(self.d, vkDestroyBuffer));
        let mut req = VkMemoryRequirements::default();
        unsafe {
            vk!(self.d, vkGetBufferMemoryRequirements)(self.device.raw, buffer.raw, &mut req)
        };
        let memory = self.memory(
            req,
            VkMemoryPropertyFlags::HOST_VISIBLE | VkMemoryPropertyFlags::HOST_COHERENT,
        )?;
        let mut mapped = ptr::null_mut();
        check(
            unsafe {
                vk!(self.d, vkMapMemory)(
                    self.device.raw,
                    memory.raw,
                    0,
                    VK_WHOLE_SIZE,
                    VkMemoryMapFlags::default(),
                    &mut mapped,
                )
            },
            "vkMapMemory",
        )?;
        check(
            unsafe { vk!(self.d, vkBindBufferMemory)(self.device.raw, buffer.raw, memory.raw, 0) },
            "vkBindBufferMemory",
        )?;
        Ok(Buffer {
            buffer,
            _memory: memory,
            mapped: mapped.cast(),
            bytes,
        })
    }

    pub fn depth(&self, extent: VkExtent2D) -> Result<Depth, Error> {
        let info = VkImageCreateInfo {
            imageType: VkImageType::TYPE_2D,
            format: DEPTH_FORMAT,
            extent: VkExtent3D {
                width: extent.width,
                height: extent.height,
                depth: 1,
            },
            mipLevels: 1,
            arrayLayers: 1,
            samples: VkSampleCountFlags::COUNT_1,
            tiling: VkImageTiling::OPTIMAL,
            usage: VkImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
            sharingMode: VkSharingMode::EXCLUSIVE,
            initialLayout: VkImageLayout::UNDEFINED,
            ..Default::default()
        };
        let mut image = VkImage::null();
        check(
            unsafe { vk!(self.d, vkCreateImage)(self.device.raw, &info, ptr::null(), &mut image) },
            "vkCreateImage",
        )?;
        let image = self.own(image, vk!(self.d, vkDestroyImage));
        let mut req = VkMemoryRequirements::default();
        unsafe { vk!(self.d, vkGetImageMemoryRequirements)(self.device.raw, image.raw, &mut req) };
        let memory = self.memory(req, VkMemoryPropertyFlags::DEVICE_LOCAL)?;
        check(
            unsafe { vk!(self.d, vkBindImageMemory)(self.device.raw, image.raw, memory.raw, 0) },
            "vkBindImageMemory",
        )?;
        let view = self.view(image.raw, DEPTH_FORMAT, VkImageAspectFlags::DEPTH)?;
        Ok(Depth {
            view,
            image,
            _memory: memory,
        })
    }

    pub fn view(
        &self,
        image: VkImage,
        format: VkFormat,
        aspect: VkImageAspectFlags,
    ) -> Result<Owned<VkImageView>, Error> {
        let info = VkImageViewCreateInfo {
            image,
            viewType: VkImageViewType::TYPE_2D,
            format,
            subresourceRange: range(aspect),
            ..Default::default()
        };
        let mut view = VkImageView::null();
        check(
            unsafe {
                vk!(self.d, vkCreateImageView)(self.device.raw, &info, ptr::null(), &mut view)
            },
            "vkCreateImageView",
        )?;
        Ok(self.own(view, vk!(self.d, vkDestroyImageView)))
    }
}

pub(super) fn range(aspect: VkImageAspectFlags) -> VkImageSubresourceRange {
    VkImageSubresourceRange {
        aspectMask: aspect,
        levelCount: 1,
        layerCount: 1,
        ..Default::default()
    }
}
