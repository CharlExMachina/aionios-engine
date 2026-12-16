# Raw Vulkan bindings

`aion-vk-sys` holds raw Vulkan 1.4 bindings generated in-tree from the pinned Khronos registry (`crates/aion-vk-sys/registry/vk.xml`, Vulkan 1.4.363). It has no runtime dependencies and no link-time dependency on Vulkan. `VulkanLibrary::load` opens `libvulkan.so.1` with `dlopen`, and every command is reached through a dispatch table (`VkEntryFn`, `VkInstanceFn`, `VkDeviceFn`). The public API is raw `unsafe`. Only boundary crates on the unsafe allowlist may depend on it. Building, testing and updating the registry are described in the crate [README](../crates/aion-vk-sys/README.md) and the [registry README](../crates/aion-vk-sys/registry/README.md).

## What is generated

The bindings cover every `<feature>` of the `vulkan` API (1.0 to 1.4) plus the extension allowlist in `gen/mod.rs` (`EXTENSION_ALLOWLIST`), listed at run time in `GENERATED_EXTENSIONS`. The allowlist groups:

- Wayland WSI and HDR output: surface, Wayland surface, swapchain, surface capabilities 2, surface and swapchain maintenance 1 (KHR and EXT), swapchain colour space, HDR metadata.
- Pacing and timing: present id and present wait, present id 2 and present wait 2, present timing, calibrated timestamps (KHR and EXT), AMD anti-lag. Present id and present wait are the fallback when the `2` versions are missing.
- Descriptor heap, unified image layouts, pipeline binary.
- GPU selection, diagnostics and interop: physical-device DRM, debug utils, external memory fd, dma-buf, DRM format modifiers, external semaphore fd.
- Mesh shader, ray query, acceleration structure and deferred host operations.

An extension that was promoted to core keeps some `<require depends="...">` blocks in its own entry. The generator takes each such block whose `depends` holds for core plus the allowlist but not for core alone. For the pinned registry these are the stage and access bits that `VK_KHR_synchronization2` adds with `VK_EXT_mesh_shader` and with `VK_KHR_acceleration_structure`, the buffer usage bits that `VK_KHR_maintenance5` adds with `VK_KHR_acceleration_structure`, and the tool purpose bits that `VK_EXT_tooling_info` adds with `VK_EXT_debug_utils`. Blocks that core alone satisfies only repeat core items under extension names and are skipped.

Window-system code exists for Wayland only. No X11, Xlib, XCB, Win32, Android, Metal, DirectFB, QNX, Fuchsia, GGP or OHOS type, struct, command or extension is generated. The only exceptions are core enum values that name another platform's handle or driver as a plain number. They import nothing from that platform:

- `VkExternalMemoryHandleTypeFlags::{OPAQUE_WIN32, OPAQUE_WIN32_KMT, D3D11_TEXTURE, D3D11_TEXTURE_KMT, D3D12_HEAP, D3D12_RESOURCE}` (core 1.1)
- `VkExternalSemaphoreHandleTypeFlags::{OPAQUE_WIN32, OPAQUE_WIN32_KMT, D3D12_FENCE}` and its `D3D11_FENCE` alias (core 1.1)
- `VkExternalFenceHandleTypeFlags::{OPAQUE_WIN32, OPAQUE_WIN32_KMT}` (core 1.1)
- `VkDriverId::GGP_PROPRIETARY` (core 1.2)

## Naming

- Types, struct fields, commands and constants keep their C names (`VkInstanceCreateInfo::ppEnabledExtensionNames`, `PFN_vkCreateInstance`, `VK_WHOLE_SIZE`). A field named after a Rust keyword uses a raw identifier (`r#type`).
- Enum and bitmask values are associated constants. The type prefix, the type's own vendor suffix and a trailing `_BIT` are removed: `VK_FORMAT_R8G8B8A8_UNORM` is `VkFormat::R8G8B8A8_UNORM`, `VK_PRESENT_MODE_FIFO_KHR` is `VkPresentModeKHR::FIFO`, `VK_IMAGE_USAGE_TRANSFER_SRC_BIT` is `VkImageUsageFlags::TRANSFER_SRC`. A name that would start with a digit keeps the last prefix word (`VkImageType::TYPE_2D`, `VkSampleCountFlags::COUNT_1`).
- An enum's `name()` returns the C name of a known value, the first name for aliased values. `Debug` prints that name, or the type and the number for an unknown value.
- Enums are `#[repr(transparent)]` newtypes over `i32`. Bitmasks are `#[repr(transparent)]` newtypes over `VkFlags` or `VkFlags64` with `|`, `&`, `^`, `!`, `contains` and `intersects`.
- `VkFooFlagBits` is a type alias of `VkFooFlags`, so a single bit and a mask are the same Rust type.
- Type aliases from promoted extensions stay (`VkFooKHR` is `VkFoo`). Each command alias has its own dispatch slot.
- Struct members and parameters of callback type are `Option<PFN_...>`, because C allows them to be null.
- C bitfields (only `VkAccelerationStructureInstanceKHR`) are packed into one `u32` per 32 bits, low bit first, named `first_and_second`.
- `wl_display` and `wl_surface` are opaque types, used only behind a pointer.

## Defaults

`Default` zeroes every field and sets `sType`, also in a tagged struct embedded by value: `VkComputePipelineCreateInfo::stage` starts as `PIPELINE_SHADER_STAGE_CREATE_INFO`. A union's `Default` is all zeros. When a union variant is a tagged struct, pick the variant and set its `sType` yourself. The generator refuses an untagged struct that embeds a struct whose `Default` sets an `sType`, because such a struct can only get an all-zero `Default`. The pinned registry has none.

## Loading

- `VulkanLibrary::load` opens `libvulkan.so.1`. `VulkanLibrary::load_from` opens a given soname or path. Both resolve the global commands into `entry`.
- After a successful load the wrapper keeps its loader handle and never closes it. That is the only lifetime it extends. Vulkan objects keep their own lifetimes, and code inside drivers and layers is mapped and unmapped by the loader as instances and devices come and go.
- A library without `vkGetInstanceProcAddr` fails with `LoadError::MissingEntryPoint` and is closed again before the call returns.
- A missing library fails with `LoadError::LibraryNotFound`, which names the library, the `dlerror` text and the packages to install.
- Off Linux, loading fails with `LoadError::UnsupportedPlatform`.
- `load_instance` resolves the instance table through `vkGetInstanceProcAddr(instance, name)`. `load_device` resolves the device table through `vkGetDeviceProcAddr(device, name)` and returns `None` when the instance table has no `vkGetDeviceProcAddr`.

A dispatch slot is `None` when the loader or driver returned NULL for that exact name. Each alias is looked up by its own name, so a driver that exposes only the EXT spelling fills only the EXT slot. A `Some` slot means only that the lookup succeeded. The loader returns pointers for commands whose extension was not enabled, for example instance-level lookups of device-extension commands. Before calling a command, check that the API version, extension (supported and enabled) and feature bits it needs are present, and that the instance or device the table was loaded for is alive.

## Safety contracts

- `VulkanLibrary::load` and `load_from`: opening a library runs its initialisers, so the library must be trusted. If it exports `vkGetInstanceProcAddr`, that export must be a Vulkan loader's entry point. A library that does not export it is rejected and closed.
- `VulkanLibrary::load_instance`: `instance` must be a live instance created through this library. The returned table may be used only while `instance` is alive.
- `load_device`: when the instance table has `vkGetDeviceProcAddr`, `device` must be a live device created from the instance that table was loaded for, and the returned table may be used only while `device` is alive. When it has none, `device` is not used.
- `VkEntryFn::load`, `VkInstanceFn::load`, `VkDeviceFn::load`: `get` must return either `None` or a pointer to the command with exactly the asked name and its signature, valid for the object the table will be used with.
- `vk_push_next(base, next)` links one detached structure in front of `base`'s `pNext` chain. Afterwards `base.pNext` points at `next`, and `next.pNext` holds the value `base.pNext` had. Only the two structures passed by `&mut` are written. No pointer found in a chain is written through, so a chain of shared or read-only structures is never modified. Several pushes prepend in call order: pushing `a`, then `b`, gives `base -> b -> a`. Before writing anything it panics when `next.pNext` is not null, and when `next` is already the head of `base`'s chain. A successful link carries these obligations:
  - `next` must not already be in `base`'s chain below the head.
  - `next` must stay at the same address and alive until the last use of `base`, by Vulkan or by code that walks the chain.
  - Until then `next` is read and written only through the chain, except where Vulkan writes output structures during a call.
  - The chain must satisfy Vulkan's valid-usage rules for `base`: live structures, each `sType` at most once unless the registry allows repeats.
- `VkHandle`: `OBJECT_TYPE` is the handle's `VkObjectType`, and `as_raw` returns the value Vulkan expects in `VkDebugUtilsObjectNameInfoEXT::objectHandle`. Implement it only for Vulkan handle types.
- `VkTaggedStructure`: the type is `#[repr(C)]` and starts with the `VkBaseOutStructure` prefix, a `VkStructureType sType` at offset 0 then a `pNext` pointer at the offset of `VkBaseOutStructure::pNext`. `STRUCTURE_TYPE` is its registry `sType` value.
- `VkExtends<Base>`: implemented only for the pairs the registry lists in `structextends`.

Clippy's `missing_safety_doc` lint asks for these contracts as doc comments. Code comments are not used in this repository, so the contracts live here and the crate's lint table turns that lint off.

## Unsafe code inside the crate

- The dispatch tables convert each `PFN_vkVoidFunction` to the command's own `PFN_*` type. Every `PFN_*` is a non-null function pointer of the same size, and the caller of `load` guarantees each name resolves to its own signature.
- `vk_push_next` reads and writes the `pNext` of the two structures it holds by `&mut`. `VkTaggedStructure` guarantees both start with the `VkBaseOutStructure` header.
- `all_zero_bytes` returns an all-zero value of a type marked `AllZeroBytesValid`. The generator marks every generated struct and union, whose fields are integers, floats, raw pointers, `Option` of function pointers, handles, enum and bitmask newtypes, or arrays, structs and unions of those. All-zero bytes are a valid value of each.
- Dispatchable handles are `Send` and `Sync`. A handle is an opaque identifier, and Vulkan's external synchronisation rules apply to calls, not to moving the value.
- The loader calls `dlopen`, `dlsym`, `dlerror` and `dlclose`, which glibc and musl provide in libc and which are thread-safe there.

`tests/reach.rs` lists every unsafe block and unsafe function in the crate, with the test that reaches it.

## Generator

`gen/` reads `registry/vk.xml` and returns the text of every generated file. `examples/generate.rs` writes the files and `tests/regenerate.rs` fails when the committed files differ. Only elements whose `api` attribute is absent or lists `vulkan` are read, so Vulkan SC variants never reach the output. The generated files carry no comments. A generated file imports `crate::*` only when it names an item defined in another module.

The generator fails, and names the item, when:

- an allowlisted extension is missing from `vk.xml`, is not for the `vulkan` API, belongs to a platform other than Wayland, or has a `depends` that core 1.4 plus the allowlist does not satisfy;
- a promoted extension whose interaction block is taken belongs to a platform;
- a required type comes from a system header other than `vk_platform` and `wayland-client.h`, or is an opaque platform base type;
- a feature has a `<remove>` block for `vulkan`;
- a constant uses an expression other than a number, a float or `(~N)` with a C integer suffix;
- a constant alias has no defined target, or aliases form a cycle;
- two values of one enum map to the same Rust name with different values;
- a bitfield group is not 32 bits;
- an untagged struct embeds a struct whose `Default` sets an `sType`.

A required type may name an `sType` or object-type value that only a non-allowlisted extension adds. `VK_EXT_descriptor_heap` requires `VkTensorARM`, whose object type comes from `VK_ARM_tensors`. The generator pulls exactly those values from wherever the registry defines them.

## Tests

- `regenerate` compares the committed files with the generator output, checks that every promoted-extension interaction item is generated (an independent walk of `vk.xml`), that every embedded tagged member gets its own `Default`, and the generator's parsing and rejection rules.
- `abi` compiles C against the system Vulkan headers of exactly the registry's version and compares struct and union sizes and alignments, every member's offset, size and type, the bitfield words, every `PFN_*` signature, and every enum value and constant (floats by bit pattern). An `i8` may be C `char` or `signed char`, and an array parameter is compared as the pointer it decays to.
- `platform_gate` scans every file of the crate except `registry/` and `tests/gate_data/` for X11 tokens, for Vulkan item names that contain another platform's name, and for extensions `vk.xml` assigns to a platform other than Wayland. Markdown is skipped and any other unknown file type is reported. `smoke` scans its own binary with `nm` and `ldd` for X11 symbols and libraries.
- `loader` checks dispatch-table resolution with signature-correct fake commands, the load errors, and that a rejected library is unmapped again (a shared library built at test time from C).
- `smoke` creates a Vulkan 1.4 instance with the validation layer and a debug-utils messenger, lists every device with its driver and allowlisted extensions, reads features through a `pNext` chain, creates a device with a timeline semaphore, and requires zero validation messages.

Smoke mode comes from two variables, read when each test starts. `AION_VK_SMOKE_REQUIRE` is off when unset or `0` and on when `1`. Any other value, the empty string included, fails the test. `AION_VK_SMOKE_PROFILE` is unset, `default` or `radv-reference`, and any other value fails the test. In the default mode a host that cannot run the smoke test skips it with the reason: no loader, a loader older than 1.4 (a loader without `vkEnumerateInstanceVersion` is Vulkan 1.0), no validation layer, no debug utils, no compatible driver (`VK_ERROR_INCOMPATIBLE_DRIVER` from `vkCreateInstance`), no physical device, or a device older than Vulkan 1.3. With `AION_VK_SMOKE_REQUIRE=1` or the `radv-reference` profile each of these fails. Other errors and validation messages fail in every mode. `radv-reference` also requires at least one RADV device and, on every RADV device, the ten extensions the Linux backend is built around.
