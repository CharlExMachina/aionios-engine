# Pinned Vulkan registry

`vk.xml` is the Khronos Vulkan API Registry, **version 1.4.363**, copied byte for
byte from `/usr/share/vulkan/registry/vk.xml` of the Arch package
`vulkan-headers 1:1.4.363.0-1`.

- SHA-256: `55ec60950cfb18c3575dcf5fd52741b2bb70eb1e466408f803a91049973ee6fb`
- Upstream: <https://github.com/KhronosGroup/Vulkan-Docs> (`xml/vk.xml`, tag `v1.4.363`)

## License

`vk.xml` is Copyright 2015-2026 The Khronos Group Inc. and is licensed
`SPDX-License-Identifier: Apache-2.0 OR MIT`, as stated in the comment at the
top of the file, which is kept unchanged. The Rust code in `src/generated/` is
derived from it by `gen/` and carries the same license terms.

## Updating

1. Replace `vk.xml` with the new registry and update the version and hash above.
2. `RUSTUP_TOOLCHAIN=1.99.1 cargo run -p aion-vk-sys --example generate`
3. Review the diff of `src/generated/` and `tests/generated/`, then run the ABI
   test against headers of the same version.

The build never reads the system copy of the registry or the generator; only
the checked-in output is compiled.

The `generate` example links the library, so it needs the *current* output
to compile. If a generator change ever writes output that does not compile,
restore the last good files (`git checkout -- crates/aion-vk-sys/src/generated`)
and run the fixed generator again.
