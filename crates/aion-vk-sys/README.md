# aion-vk-sys

Raw Vulkan 1.4 bindings for Aionios, generated in-tree from the pinned Khronos
registry (`registry/vk.xml`, 1.4.363). Wayland is the only window system. No
runtime dependencies: `libvulkan.so.1` is opened with `dlopen`. See
[`docs/VkSys.md`](../../docs/VkSys.md) for naming rules, safety contracts and
guarantees, and [`registry/README.md`](registry/README.md) for the registry pin
and how to update it.

## Regenerating

```sh
RUSTUP_TOOLCHAIN=1.99.1 cargo run --locked -p aion-vk-sys --example generate
```

Writes `src/generated/` and `tests/generated/`. A second run must print only
`unchanged`. `tests/regenerate.rs` fails when the committed files differ from
the generator's output.

## Tests

The ordinary `cargo test --locked --workspace` runs everything below on any
host. Checks that need a particular Vulkan host skip with a printed reason
(`SKIPPED ...: <reason>`) when that host is not there.

| Test | Needs | Without it |
| --- | --- | --- |
| `regenerate`, `api`, `chain`, `platform_gate` | nothing | always run |
| `loader` | the C compiler that links the tests (Linux) | always run |
| `abi` | Linux, a C compiler, Vulkan headers of exactly 1.4.363 | skipped with the reason |
| `smoke` | Linux, Vulkan loader >= 1.4, `VK_LAYER_KHRONOS_validation`, a compatible driver, a Vulkan 1.3+ device | skipped with the reason |
| `smoke` (symbol scan) | Linux, `nm` and `ldd` | skipped with the reason |

Switches (`0` or unset is off, `1` is on; any other value, the empty string
included, fails the test):

- `AION_VK_ABI_REQUIRE=1`: missing or mismatched headers, or no C compiler,
  fail the ABI test instead of skipping it.
- `AION_VK_SMOKE_REQUIRE=1`: no loader, a loader older than 1.4 (a loader
  without `vkEnumerateInstanceVersion` counts as 1.0), no validation layer, no
  compatible driver, no device or a device older than 1.3 fail the smoke test,
  and a missing `nm`/`ldd` fails the symbol scan.
- `AION_VK_SMOKE_PROFILE=radv-reference`: the dev machine (Mesa RADV 26.3 on
  RDNA2/RDNA3). Requires at least one RADV device and, on every RADV device,
  the ten extensions the Linux backend is built around (swapchain, present
  id2/wait2, present timing, calibrated timestamps, anti-lag, descriptor
  heap, physical-device DRM, HDR metadata, swapchain maintenance1). Implies
  `AION_VK_SMOKE_REQUIRE=1`. Unset or `default` is the plain run, which only
  checks that probing and reporting work; any other value fails the test.
- `AION_VK_INCLUDE_DIR=<dir>`: use `<dir>/vulkan/*.h` for the ABI test
  (searched before the system include path).

Implicit layers must be off for the smoke test. When `VK_LOADER_LAYERS_DISABLE`
is unset the test re-runs itself in a child process with
`VK_LOADER_LAYERS_DISABLE=~implicit~`.

### Vulkan job

The mandatory Vulkan job on the reference machine (Arch, Mesa 26.3 RADV,
`vulkan-headers` and `vulkan-validation-layers` 1.4.363):

```sh
VK_LOADER_LAYERS_DISABLE='~implicit~' AION_VK_ABI_REQUIRE=1 AION_VK_SMOKE_REQUIRE=1 \
  AION_VK_SMOKE_PROFILE=radv-reference RUSTUP_TOOLCHAIN=1.99.1 \
  cargo test --locked -p aion-vk-sys -- --nocapture
```

In fish:

```fish
env VK_LOADER_LAYERS_DISABLE='~implicit~' AION_VK_ABI_REQUIRE=1 AION_VK_SMOKE_REQUIRE=1 \
  AION_VK_SMOKE_PROFILE=radv-reference RUSTUP_TOOLCHAIN=1.99.1 \
  cargo test --locked -p aion-vk-sys -- --nocapture
```

On another Vulkan 1.4 host with headers and validation layers, drop
`AION_VK_SMOKE_PROFILE` and keep both `REQUIRE` switches.

The CPU test image (`tools/linux.Dockerfile`: Debian Bookworm, `libvulkan1`
1.3, Mesa, no Vulkan headers, no validation layer) runs the ordinary suite:
the ABI and smoke tests skip with their reasons there.
