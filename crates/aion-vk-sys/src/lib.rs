#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals)]

#[macro_use]
mod macros;

#[rustfmt::skip]
mod generated;

mod loader;

pub use core::ffi::{c_char, c_int, c_void};

pub use generated::*;
pub use loader::{LIBVULKAN_SONAME, LoadError, VulkanLibrary, load_device};

pub const fn VK_MAKE_API_VERSION(variant: u32, major: u32, minor: u32, patch: u32) -> u32 {
    (variant << 29) | (major << 22) | (minor << 12) | patch
}
pub const fn VK_API_VERSION_VARIANT(version: u32) -> u32 {
    version >> 29
}
pub const fn VK_API_VERSION_MAJOR(version: u32) -> u32 {
    (version >> 22) & 0x7f
}
pub const fn VK_API_VERSION_MINOR(version: u32) -> u32 {
    (version >> 12) & 0x3ff
}
pub const fn VK_API_VERSION_PATCH(version: u32) -> u32 {
    version & 0xfff
}
pub const VK_API_VERSION_1_0: u32 = VK_MAKE_API_VERSION(0, 1, 0, 0);
pub const VK_API_VERSION_1_3: u32 = VK_MAKE_API_VERSION(0, 1, 3, 0);
pub const VK_API_VERSION_1_4: u32 = VK_MAKE_API_VERSION(0, 1, 4, 0);

/// # Safety
/// `OBJECT_TYPE` must be the handle's `VkObjectType`, and `as_raw` must return the value Vulkan expects in `VkDebugUtilsObjectNameInfoEXT::objectHandle`. Implement it only for Vulkan handle types.
pub unsafe trait VkHandle: Copy {
    const OBJECT_TYPE: VkObjectType;
    fn as_raw(self) -> u64;
}

/// # Safety
/// The type must be `#[repr(C)]` and start with the `VkBaseOutStructure` prefix: a `VkStructureType sType` at offset 0, then a `pNext` pointer at the offset of `VkBaseOutStructure::pNext`. `STRUCTURE_TYPE` must be its registry `sType` value.
pub unsafe trait VkTaggedStructure: Sized {
    const STRUCTURE_TYPE: VkStructureType;
}

/// # Safety
/// Implement it only for the pairs the registry lists in `structextends`.
pub unsafe trait VkExtends<Base> {}

/// # Safety
/// After a successful link:
/// - `next` must not already be in `base`'s chain below the head.
/// - `next` must stay at the same address and alive until the last use of `base`, by Vulkan or by code that walks the chain.
/// - Until then `next` is read and written only through the chain, except where Vulkan writes output structures during a call.
/// - The chain must satisfy Vulkan's valid-usage rules for `base`: live structures, each `sType` at most once unless the registry allows repeats.
pub unsafe fn vk_push_next<B, N>(base: &mut B, next: &mut N)
where
    B: VkTaggedStructure,
    N: VkTaggedStructure + VkExtends<B>,
{
    let base = (base as *mut B).cast::<VkBaseOutStructure>();
    let next = (next as *mut N).cast::<VkBaseOutStructure>();
    unsafe {
        assert!(
            (*next).pNext.is_null(),
            "vk_push_next: `next` is already linked (its pNext is not null); push detached structures one at a time"
        );
        assert!(
            (*base).pNext != next,
            "vk_push_next: `next` is already the head of `base`'s chain"
        );
        (*next).pNext = (*base).pNext;
        (*base).pNext = next;
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ExtensionKind {
    Instance,
    Device,
}

#[derive(Copy, Clone, Debug)]
pub struct GeneratedExtension {
    pub name: &'static core::ffi::CStr,
    pub spec_version: u32,
    pub kind: ExtensionKind,
    pub promoted_to: Option<&'static core::ffi::CStr>,
}
