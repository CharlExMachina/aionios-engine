# Pinned Vulkan registry

`vk.xml` is the Khronos Vulkan API Registry, **version 1.4.363**, copied byte for
byte from `/usr/share/vulkan/registry/vk.xml` of the Arch package
`vulkan-headers 1:1.4.363.0-1`.

- SHA-256: pinned by `aion-check` (`VK_XML_SHA256` in `crates/aion-check/src/policy.rs`), which fails on one changed byte
- Upstream: <https://github.com/KhronosGroup/Vulkan-Docs> (`xml/vk.xml`, tag `v1.4.363`)

## License

`vk.xml` is Copyright 2015-2026 The Khronos Group Inc. and is licensed
`SPDX-License-Identifier: Apache-2.0 OR MIT`, as stated in the comment at the
top of the file, which is kept unchanged. The Rust code in `src/generated/` is
derived from it by `gen/` and carries the same license terms.

## Updating

1. Replace `vk.xml` with the new registry, update the version above and the
   digest `aion-check` pins (an owner decision).
2. `RUSTUP_TOOLCHAIN=1.99.1 cargo run -p aion-vk-sys --example generate`
3. Review the diff of `src/generated/` and `tests/generated/`.
4. Install headers and validation layers of the same version and run the
   Vulkan job, which makes the ABI and smoke tests mandatory (see
   [`../README.md`](../README.md#vulkan-job)):

   ```sh
   VK_LOADER_LAYERS_DISABLE='~implicit~' AION_VK_ABI_REQUIRE=1 AION_VK_SMOKE_REQUIRE=1 \
     AION_VK_SMOKE_PROFILE=radv-reference RUSTUP_TOOLCHAIN=1.99.1 \
     cargo test --locked -p aion-vk-sys -- --nocapture
   ```

The build never reads the system copy of the registry or the generator; only
the checked-in output is compiled.
