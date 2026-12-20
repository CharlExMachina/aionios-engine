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
        self.write_at(0, src);
    }

    pub fn write_at<T: Copy>(&mut self, offset: usize, src: &[T]) {
        let size = size_of_val(src);
        assert!(
            offset
                .checked_add(size)
                .is_some_and(|end| end <= self.bytes)
        );
        unsafe { ptr::copy_nonoverlapping(src.as_ptr().cast(), self.mapped.add(offset), size) };
    }

    pub fn capacity(&self) -> usize {
        self.bytes
    }

    pub fn mapped(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.mapped, self.bytes) }
    }

    pub fn rgba(&self, _: Dev, bgra: bool) -> Vec<[u8; 4]> {
        let mut out = self.mapped().as_chunks::<4>().0.to_vec();
        if bgra {
            for pixel in &mut out {
                pixel.swap(0, 2);
            }
        }
        out
    }
}

pub(super) struct Image {
    pub view: Owned<VkImageView>,
    pub image: Owned<VkImage>,
    _memory: Owned<VkDeviceMemory>,
}

impl Device {
    fn memory(
        &self,
        req: VkMemoryRequirements,
        flags: VkMemoryPropertyFlags,
        prefer: VkMemoryPropertyFlags,
    ) -> Result<Owned<VkDeviceMemory>, Error> {
        let index = memory_type(&self.memory, req.memoryTypeBits, flags, prefer)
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
        self.mapped_buffer(bytes, usage, VkMemoryPropertyFlags::empty())
    }

    pub fn readback(&self, bytes: usize) -> Result<Buffer, Error> {
        self.mapped_buffer(
            bytes,
            VkBufferUsageFlags::TRANSFER_DST,
            VkMemoryPropertyFlags::HOST_CACHED,
        )
    }

    fn mapped_buffer(
        &self,
        bytes: usize,
        usage: VkBufferUsageFlags,
        prefer: VkMemoryPropertyFlags,
    ) -> Result<Buffer, Error> {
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
            prefer,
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

    pub fn image(
        &self,
        extent: VkExtent2D,
        format: VkFormat,
        usage: VkImageUsageFlags,
        samples: VkSampleCountFlags,
        levels: u32,
    ) -> Result<Image, Error> {
        let info = VkImageCreateInfo {
            imageType: VkImageType::TYPE_2D,
            format,
            extent: VkExtent3D {
                width: extent.width,
                height: extent.height,
                depth: 1,
            },
            mipLevels: levels,
            arrayLayers: 1,
            samples,
            tiling: VkImageTiling::OPTIMAL,
            usage,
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
        let memory = self.memory(
            req,
            VkMemoryPropertyFlags::DEVICE_LOCAL,
            VkMemoryPropertyFlags::empty(),
        )?;
        check(
            unsafe { vk!(self.d, vkBindImageMemory)(self.device.raw, image.raw, memory.raw, 0) },
            "vkBindImageMemory",
        )?;
        let aspect = if format == DEPTH_FORMAT {
            VkImageAspectFlags::DEPTH
        } else {
            VkImageAspectFlags::COLOR
        };
        let subresource = VkImageSubresourceRange {
            levelCount: levels,
            ..range(aspect)
        };
        let view = self.view(image.raw, format, subresource)?;
        Ok(Image {
            view,
            image,
            _memory: memory,
        })
    }

    pub fn view(
        &self,
        image: VkImage,
        format: VkFormat,
        subresource: VkImageSubresourceRange,
    ) -> Result<Owned<VkImageView>, Error> {
        let info = VkImageViewCreateInfo {
            image,
            viewType: VkImageViewType::TYPE_2D,
            format,
            subresourceRange: subresource,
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

fn memory_type(
    memory: &VkPhysicalDeviceMemoryProperties,
    bits: u32,
    flags: VkMemoryPropertyFlags,
    prefer: VkMemoryPropertyFlags,
) -> Option<u32> {
    let has = |i: u32, wanted| {
        memory.memoryTypes[i as usize]
            .propertyFlags
            .contains(wanted)
    };
    (0..memory.memoryTypeCount)
        .filter(|&i| bits & (1 << i) != 0 && has(i, flags))
        .min_by_key(|&i| !has(i, prefer))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_types_prefer_the_requested_flags_and_otherwise_take_the_first_fit() {
        let local = VkMemoryPropertyFlags::DEVICE_LOCAL;
        let host = VkMemoryPropertyFlags::HOST_VISIBLE | VkMemoryPropertyFlags::HOST_COHERENT;
        let cached = VkMemoryPropertyFlags::HOST_CACHED;
        let none = VkMemoryPropertyFlags::empty();
        let types = [local, host, local | host, host | cached];
        let mut memory = VkPhysicalDeviceMemoryProperties {
            memoryTypeCount: types.len() as u32,
            ..Default::default()
        };
        for (slot, flags) in memory.memoryTypes.iter_mut().zip(types) {
            slot.propertyFlags = flags;
        }
        assert_eq!(memory_type(&memory, !0, host, none), Some(1));
        assert_eq!(memory_type(&memory, !0, host, cached), Some(3));
        assert_eq!(memory_type(&memory, 0b0110, host, cached), Some(1));
        assert_eq!(memory_type(&memory, 0b0100, host, cached), Some(2));
        assert_eq!(memory_type(&memory, 0b0001, host, cached), None);
        assert_eq!(memory_type(&memory, !0, local, none), Some(0));
    }
}
