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
//! Core Vulkan 1.0 to 1.4 plus the extensions in [`GENERATED_EXTENSIONS`]
//! (and the interaction values those extensions add to core features).
//! Window-system code exists for Wayland only: no X11/Xlib/XCB, Win32,
//! Android, Metal, DirectFB, QNX, Fuchsia, GGP or OHOS type, struct, command
//! or extension is generated, and the generator refuses to produce one
//! (`gen/mod.rs`). `tests/platform_gate.rs` checks the crate's source and
//! `tests/smoke.rs` the symbols and libraries of a binary that links it.
//!
//! The only exceptions are core enum values that name another platform's
//! handle or driver as a plain number; they import nothing from that
//! platform:
//!
//! - `VkExternalMemoryHandleTypeFlags::{OPAQUE_WIN32, OPAQUE_WIN32_KMT,
//!   D3D11_TEXTURE, D3D11_TEXTURE_KMT, D3D12_HEAP, D3D12_RESOURCE}` (core 1.1),
//! - `VkExternalSemaphoreHandleTypeFlags::{OPAQUE_WIN32, OPAQUE_WIN32_KMT,
//!   D3D12_FENCE}` and its `D3D11_FENCE` alias (core 1.1),
//! - `VkExternalFenceHandleTypeFlags::{OPAQUE_WIN32, OPAQUE_WIN32_KMT}`
//!   (core 1.1),
//! - `VkDriverId::GGP_PROPRIETARY` (core 1.2).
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
//! # Defaults
//!
//! `Default` zeroes every field and sets `sType`, also in a tagged struct
//! embedded by value (`VkComputePipelineCreateInfo::stage` starts as
//! `PIPELINE_SHADER_STAGE_CREATE_INFO`). A union's `Default` is all zeros: when
//! a union variant is a tagged struct, pick the variant and set its `sType`
//! yourself.
//!
//! # Guarantees
//!
//! `tests/abi.rs` checks against the C headers of the same Vulkan version:
//! struct and union sizes and alignments, every member's offset, size and
//! type, the packing of the bitfield words, every `PFN_*` command and
//! callback signature, and every enum value and constant. The generated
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

/// A struct that starts with `VkStructureType sType; const void* pNext;` (or
/// `void* pNext`).
///
/// # Safety
/// The implementing type must be `#[repr(C)]` and start with exactly the
/// prefix of `VkBaseOutStructure`: a `VkStructureType sType` at offset 0
/// followed by a `pNext` pointer (`*const c_void` or `*mut c_void`) at the
/// offset of `VkBaseOutStructure::pNext`, so a pointer to it may be read and
/// written as a `VkBaseOutStructure` header. `STRUCTURE_TYPE` must be its
/// registry `sType` value.
pub unsafe trait VkTaggedStructure: Sized {
    /// The `sType` value `Default` writes.
    const STRUCTURE_TYPE: VkStructureType;
}

/// `Self` may be chained into the `pNext` of `Base` (registry `structextends`).
///
/// # Safety
/// Only implement for pairs listed in the registry.
pub unsafe trait VkExtends<Base> {}

/// Link one detached structure in front of `base`'s `pNext` chain.
///
/// Afterwards `base.pNext` points at `next`, and `next.pNext` holds the value
/// `base.pNext` had before the call. Only the two structures passed by `&mut` are
/// written; no pointer found in a chain is ever written through, so a chain
/// made of shared or read-only structures is never modified. Only allowed
/// for structures the registry says may extend `base`. Several pushes
/// prepend in call order: pushing `a`, then `b`, gives `base -> b -> a`.
///
/// # Panics
/// Before writing anything, when `next.pNext` is not null (`next` is already
/// linked to something; build longer chains one node at a time), or when
/// `next` is already the head of `base`'s chain.
///
/// # Safety
/// - `next` must not already be anywhere in `base`'s chain (only the head is
///   checked), or the chain becomes a cycle.
/// - `next` must stay at the same address and stay alive until the last use
///   of `base` (by Vulkan or by code that walks the chain).
/// - Until that last use, `next` must not be moved, and must not be read or
///   written other than through the chain (`base.pNext` now holds a pointer
///   derived from the `&mut` borrow of `next`), except where Vulkan writes
///   output structures during a call.
/// - `base`'s existing chain must satisfy the Vulkan valid-usage rules for
///   `base` (live structures, each `sType` at most once unless the registry
///   allows repeats), and adding `next` must keep it that way.
pub unsafe fn vk_push_next<B, N>(base: &mut B, next: &mut N)
where
    B: VkTaggedStructure,
    N: VkTaggedStructure + VkExtends<B>,
{
    let base = (base as *mut B).cast::<VkBaseOutStructure>();
    let next = (next as *mut N).cast::<VkBaseOutStructure>();
    // SAFETY: both pointers come from live `&mut` borrows of types whose
    // prefix is a `VkBaseOutStructure` header (`VkTaggedStructure`), so their
    // `pNext` fields can be read and written through them. Nothing else is
    // dereferenced.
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
