# Vulkan bindings

[`aion.vk`](../pkg/vk/loader.blood) holds the Vulkan calls and records the Linux renderer uses. [`aion.vk.gen`](../pkg/vkgen/main.blood) writes them from the pinned Khronos registry, Vulkan 1.4.363. Nothing links to Vulkan: `Library.open` loads `libvulkan.so.1` at run time and looks up every command by name. Only [aion.vulkan](Vulkan.md) depends on this package, and games use the safe host above it.

| Path | Holds |
| --- | --- |
| `pkg/vkgen/registry/vk.xml` | The registry, byte for byte. Its [README](../pkg/vkgen/registry/README.md) has the licence and the steps to update it |
| `pkg/vkgen/roots.blood` | The commands, extensions and chained records the renderer asks for |
| `pkg/vk/generated/` | The generator's output |
| `pkg/vk/loader.blood` | Loading, lookup and the errors |
| `pkg/vk/stack.blood` | The memory that holds arrays and chained records during a call |

## What is generated

The generator starts from the names in `roots.blood` and follows every type they mention. Today that is 85 commands and 86 records. To use another command, add its name to `COMMANDS` and run `blood run pkg/vkgen` from the repository root. A record that is only reached through a `pNext` chain goes in `CHAINED`.

Wayland is the only window system. A test fails when the output names X11, XCB, Win32, Android, Metal or another platform.

The generator refuses what it cannot represent and names the item: a command that no core version or listed extension provides, an opaque platform type, a list without a count, a bit field, untyped memory without an entry in `UNTYPED`, or two Vulkan names that would get the same Blood name.

## Names

- Types lose `Vk` and the vendor tag: `VkSwapchainCreateInfoKHR` is `SwapchainCreateInfo`. `VkResult` is `Status`, because Blood has a `Result`.
- Fields and commands are snake case without the pointer marks: `ppEnabledLayerNames` is `enabled_layer_names` and `vkQueuePresentKHR` is `queue_present`.
- Values lose the prefix of their type and a trailing `_BIT`: `VK_FORMAT_R8G8B8A8_UNORM` is `Format.R8G8B8A8_UNORM`. A name that would start with a digit keeps the last prefix word, as in `ImageType.TYPE_2D`.
- A `FlagBits` type and its `Flags` type are one type with `with` and `contains`.
- Every field has a default of zero, and `s_type` has the value of its record. `SubmitInfo {}` is a valid empty submission.

## Calls

`InstanceApi`, `DeviceApi`, `SwapchainApi` and the smaller tables hold one looked-up address per command. Loading a table fails with `Missing`, which names the command, so an unavailable command is found before the first call and not during a frame.

A command that returns a `VkResult` fails with `Refused { command, status }` when the status is negative. A positive status, such as `SUBOPTIMAL_KHR` or `NOT_READY`, is an outcome and comes back as a value.

A record with pointers needs its targets at a fixed address. `T.place(items, mut stack)` copies items onto a `Stack` and returns a `T.Ref`, which only fits a field that points to `T`. The renderer clears the stack before each group of calls and reuses its 16 KB, so recording a frame allocates nothing.

`LoadError` tells a missing library, which names the package to install, from a file that is not a Vulkan loader and from a platform other than Linux.

## Layout facts

Blood lays out a `@repr(C)` record, and the C compiler lays out the same record in the Khronos headers. The tests compare the two through facts that were read from the C headers of tag `v1.4.363` once and are recorded as constants. They need no C compiler and no headers.

| Test | Recorded fact |
| --- | --- |
| `layout_tests.blood` in `pkg/vk` | Size, alignment and member offsets of each record, on one line per record |
| `C_MEMBERS` in `pkg/vkgen/generate_tests.blood` | SHA-256 of one line `VkRecord.member offset size` for each member, in output order |
| `C_VALUES` in the same file | SHA-256 of one line `VK_NAME number` for each enum value and flag, in output order |

After a registry update or a new root, record the facts again. Print the same lines from a C program that includes `vulkan/vulkan_core.h` and `vulkan/vulkan_wayland.h` of the matching tag and uses `sizeof`, `_Alignof` and `offsetof`, then compare them with what the tests compute. Never copy the values the Blood code prints: they would agree with themselves.

## Tests

`blood test pkg/vk pkg/vkgen` runs on every host. The generator's tests compare the committed files with a fresh run, check the recorded facts and feed it registries it must refuse. The binding tests check loading errors, placed memory and flags. Calls to a real driver are covered by the [renderer's tests](Vulkan.md#tests).
