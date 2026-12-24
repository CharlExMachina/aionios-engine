# Vulkan bindings

[`aion.vk`](../pkg/vk/generated/commands.blood) holds the Vulkan calls and records the Linux renderer uses. [`aion.vk.gen`](../pkg/vkgen/main.blood) writes them from the pinned Khronos registry, Vulkan 1.4.363. Each command is an ordinary foreign function with its C name, and the package links `libvulkan`. Only [aion.vulkan](Vulkan.md) calls them, and games use the safe host above it. A program that draws lists the package to [give it its foreign functions](Packages.md#what-a-game-writes) and names nothing in it but `aion.vk.Live`, which [the checker](Check.md#raw-vulkan) holds.

| Path | Holds |
| --- | --- |
| `pkg/vkgen/registry/vk.xml` | The registry, byte for byte. Its [README](../pkg/vkgen/registry/README.md) has the licence and the steps to update it |
| `pkg/vkgen/roots.blood` | The commands, extensions and chained records the renderer asks for |
| `pkg/vk/generated/` | The generator's output |
| `pkg/vk/status.blood` | The error of a refused command |
| `pkg/vk/stack.blood` | The memory that holds arrays and chained records during a call |

## What is generated

The generator starts from the names in `roots.blood` and follows every type they mention. Today that is 85 commands and 90 records. To use another command, add its name to `COMMANDS` and run `blood run pkg/vkgen` from the repository root. A record that is only reached through a `pNext` chain goes in `CHAINED`.

A command has to be in the loader's own exports, because the program calls it by name. [A test](../pkg/start/start_tests.blood) asks the installed `libvulkan.so.1` for every name in `COMMANDS`, so one that the loader does not export is found when it is added. Such a command cannot be used. The `export` field that the registry gives a command says something else and would refuse eleven of the ones in use.

Wayland is the only window system. A test fails when the output names X11, XCB, Win32, Android, Metal or another platform.

The generator refuses what it cannot represent and names the item: a command that no core version or listed extension provides, an opaque platform type, a list without a count, a bit field, untyped memory without an entry in `UNTYPED`, or two Vulkan names that would get the same Blood name.

## Names

- Types lose `Vk` and the vendor tag: `VkSwapchainCreateInfoKHR` is `SwapchainCreateInfo`. `VkResult` is `Status`, because Blood has a `Result`.
- Fields and commands are snake case without the pointer marks: `ppEnabledLayerNames` is `enabled_layer_names` and `vkCreateInstance` is `create_instance`.
- A command whose first argument is a handle is a method of that handle, without the words that the handle says already: `vkQueuePresentKHR` is `Queue.present` and `vkCmdDraw` is `CommandBuffer.draw`.
- Values lose the prefix of their type and a trailing `_BIT`: `VK_FORMAT_R8G8B8A8_UNORM` is `Format.R8G8B8A8_UNORM`. A name that would start with a digit keeps the last prefix word, as in `ImageType.TYPE_2D`.
- A `FlagBits` type and its `Flags` type are one type with `with` and `contains`.
- Every field has a default of zero, and `s_type` has the value of its record. `SubmitInfo {}` is a valid empty submission.

## Calls

The service `Command` declares every command once, and a command that fills a list a second time, to ask for the length. `aion.vk.Live` is the bundle that a program provides. There is no table and no lookup, so a call costs what the loader's own function costs.

A command that returns a `VkResult` fails with `Refused { command, status }` when the status is negative. A positive status, such as `SUBOPTIMAL_KHR` or `NOT_READY`, is an outcome and comes back as a value.

A record with pointers needs its targets at a fixed address. `T.place(items, mut stack)` copies items onto a `Stack` and returns a `T.Ref`, which only fits a field that points to `T`. The renderer clears the stack before each group of calls and reuses its 16 KB, so recording a frame allocates nothing.

## Layout facts

Blood lays out a `@repr(C)` record, and the C compiler lays out the same record in the Khronos headers. The tests compare the two through facts that were read from the C headers of tag `v1.4.363` once and are recorded as constants. They need no C compiler and no headers.

| Test | Recorded fact |
| --- | --- |
| `layout_tests.blood` in `pkg/vk` | Size, alignment and member offsets of each record, on one line per record |
| `C_MEMBERS` in `pkg/vkgen/generate_tests.blood` | SHA-256 of one line `VkRecord.member offset size` for each member, in output order |
| `C_VALUES` in the same file | SHA-256 of one line `VK_NAME number` for each enum value and flag, in output order |

After a registry update or a new root, record the facts again. Print the same lines from a C program that includes `vulkan/vulkan_core.h` and `vulkan/vulkan_wayland.h` of the matching tag and uses `sizeof`, `_Alignof` and `offsetof`, then compare them with what the tests compute. Never copy the values the Blood code prints: they would agree with themselves.

## Tests

`blood test pkg/vk pkg/vkgen` runs on every host. The generator's tests compare the committed files with a fresh run, check the recorded facts and feed it registries it must refuse. The binding tests check refused commands, placed memory and flags. Calls to a real driver are covered by the [renderer's tests](Vulkan.md#tests).
