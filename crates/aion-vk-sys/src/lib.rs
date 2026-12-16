//! Raw Vulkan bindings for Aionios, generated in-tree from the pinned Khronos
//! registry (`registry/vk.xml`, Vulkan 1.4.363).
//!
//! This crate is the unsafe floor under `aion-vulkan`. It has no runtime
//! dependencies and no link-time dependency on Vulkan: [`VulkanLibrary::load`]
//! opens `libvulkan.so.1` with `dlopen` and every command is reached through a
//! dispatch table ([`VkEntryFn`], [`VkInstanceFn`], [`VkDeviceFn`]).
//!
//! # What is generated
//!
//! Core Vulkan 1.0 to 1.4 plus the extensions in [`GENERATED_EXTENSIONS`].
//! Window-system code exists for Wayland only: no X11/Xlib/XCB, Win32,
//! Android, Metal, DirectFB, QNX, Fuchsia or GGP item is generated, and the
//! generator refuses to produce one (`gen/mod.rs`).
//!
//! # Naming
//!
//! - Types, struct fields, commands and constants keep their C names
//!   (`VkInstanceCreateInfo::ppEnabledExtensionNames`, `PFN_vkCreateInstance`,
//!   `VK_WHOLE_SIZE`). A field named after a Rust keyword uses a raw identifier
//!   (`r#type`).
//! - Enum and bitmask values are associated constants with the type prefix,
//!   the type's own vendor suffix and a trailing `_BIT` removed:
//!   `VK_FORMAT_R8G8B8A8_UNORM` is `VkFormat::R8G8B8A8_UNORM`,
//!   `VK_PRESENT_MODE_FIFO_KHR` is `VkPresentModeKHR::FIFO`,
//!   `VK_IMAGE_USAGE_TRANSFER_SRC_BIT` is `VkImageUsageFlags::TRANSFER_SRC`.
//!   A name that would start with a digit keeps the last prefix word
//!   (`VkImageType::TYPE_2D`, `VkSampleCountFlags::COUNT_1`). Every constant's
//!   doc comment gives its C name.
//! - `VkFooFlagBits` is a type alias of `VkFooFlags`.
//! - Struct members and parameters of callback type are `Option<PFN_...>`.
//! - C bitfields (only `VkAccelerationStructureInstanceKHR`) are packed into one
//!   `u32` per 32 bits, named `first_and_second`.
//!
//! # Guarantees
//!
//! Struct and union layouts, enum values and constants are checked against
//! the C headers of the same Vulkan version by `tests/abi.rs`; the generated
//! sources are checked against the generator by `tests/regenerate.rs`.

#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals)]

#[macro_use]
mod macros;

#[rustfmt::skip]
mod generated;

mod loader;

pub use core::ffi::{c_char, c_int, c_void};

pub use generated::*;
pub use loader::{LIBVULKAN_SONAME, LoadError, VulkanLibrary, load_device};

/// `VK_MAKE_API_VERSION(variant, major, minor, patch)`.
pub const fn VK_MAKE_API_VERSION(variant: u32, major: u32, minor: u32, patch: u32) -> u32 {
    (variant << 29) | (major << 22) | (minor << 12) | patch
}
/// `VK_API_VERSION_VARIANT(version)`.
pub const fn VK_API_VERSION_VARIANT(version: u32) -> u32 {
    version >> 29
}
/// `VK_API_VERSION_MAJOR(version)`.
pub const fn VK_API_VERSION_MAJOR(version: u32) -> u32 {
    (version >> 22) & 0x7f
}
/// `VK_API_VERSION_MINOR(version)`.
pub const fn VK_API_VERSION_MINOR(version: u32) -> u32 {
    (version >> 12) & 0x3ff
}
/// `VK_API_VERSION_PATCH(version)`.
pub const fn VK_API_VERSION_PATCH(version: u32) -> u32 {
    version & 0xfff
}
/// `VK_API_VERSION_1_0`.
pub const VK_API_VERSION_1_0: u32 = VK_MAKE_API_VERSION(0, 1, 0, 0);
/// `VK_API_VERSION_1_1`.
pub const VK_API_VERSION_1_1: u32 = VK_MAKE_API_VERSION(0, 1, 1, 0);
/// `VK_API_VERSION_1_2`.
pub const VK_API_VERSION_1_2: u32 = VK_MAKE_API_VERSION(0, 1, 2, 0);
/// `VK_API_VERSION_1_3`.
pub const VK_API_VERSION_1_3: u32 = VK_MAKE_API_VERSION(0, 1, 3, 0);
/// `VK_API_VERSION_1_4`.
pub const VK_API_VERSION_1_4: u32 = VK_MAKE_API_VERSION(0, 1, 4, 0);
/// `VK_HEADER_VERSION_COMPLETE`: the full version of the registry these bindings come from.
pub const VK_HEADER_VERSION_COMPLETE: u32 = VK_MAKE_API_VERSION(0, 1, 4, VK_HEADER_VERSION);

/// A Vulkan handle type.
///
/// # Safety
/// `OBJECT_TYPE` must be the `VkObjectType` of the handle, and `as_raw` must
/// return the value Vulkan expects in `VkDebugUtilsObjectNameInfoEXT::objectHandle`.
pub unsafe trait VkHandle: Copy {
    /// The `VkObjectType` that names this handle type.
    const OBJECT_TYPE: VkObjectType;
    /// The handle as the 64-bit value used by debug utils and similar APIs.
    fn as_raw(self) -> u64;
}

/// A struct that starts with `VkStructureType sType; void* pNext;`.
///
/// # Safety
/// The implementing type must be `#[repr(C)]`, start with `sType` and `pNext`,
/// and `STRUCTURE_TYPE` must be its registry `sType` value.
pub unsafe trait VkTaggedStructure: Sized {
    /// The `sType` value `Default` writes.
    const STRUCTURE_TYPE: VkStructureType;
}

/// `Self` may be chained into the `pNext` of `Base` (registry `structextends`).
///
/// # Safety
/// Only implement for pairs listed in the registry.
pub unsafe trait VkExtends<Base> {}

/// Prepend `next` (and whatever is already chained behind it) to `base`'s `pNext` chain.
///
/// After the call `base.pNext` points at `next`, and the old head of `base`'s
/// chain hangs off the last structure of `next`'s chain. Only allowed for
/// structures the registry says may extend `base`.
///
/// # Safety
/// `next` and every structure already in either chain must outlive every use
/// of `base`, and neither chain may contain a cycle or a structure twice.
pub unsafe fn vk_push_next<B, N>(base: &mut B, next: &mut N)
where
    B: VkTaggedStructure,
    N: VkTaggedStructure + VkExtends<B>,
{
    let base = (base as *mut B).cast::<VkBaseOutStructure>();
    let next = (next as *mut N).cast::<VkBaseOutStructure>();
    // SAFETY: both types start with `sType`/`pNext` (`VkTaggedStructure`), so
    // they can be read as `VkBaseOutStructure`; the caller guarantees every
    // structure in the chains is live and the chains are acyclic.
    unsafe {
        let mut last = next;
        while !(*last).pNext.is_null() {
            last = (*last).pNext;
        }
        (*last).pNext = (*base).pNext;
        (*base).pNext = next;
    }
}

/// Kind of a generated extension.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ExtensionKind {
    /// Enabled in `VkInstanceCreateInfo`.
    Instance,
    /// Enabled in `VkDeviceCreateInfo`.
    Device,
}

/// One entry of [`GENERATED_EXTENSIONS`].
#[derive(Copy, Clone, Debug)]
pub struct GeneratedExtension {
    /// `VK_..._EXTENSION_NAME`.
    pub name: &'static core::ffi::CStr,
    /// `VK_..._SPEC_VERSION` of the pinned registry.
    pub spec_version: u32,
    /// Instance or device extension.
    pub kind: ExtensionKind,
    /// The core version or extension it was promoted to, if any.
    pub promoted_to: Option<&'static core::ffi::CStr>,
    /// The extension or version that deprecates it, if any.
    pub deprecated_by: Option<&'static core::ffi::CStr>,
}
