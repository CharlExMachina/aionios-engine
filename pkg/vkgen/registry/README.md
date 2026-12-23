# Pinned Vulkan registry

`vk.xml` is the Khronos Vulkan API Registry, **version 1.4.363**, copied byte for
byte from `/usr/share/vulkan/registry/vk.xml` of the Arch package
`vulkan-headers 1:1.4.363.0-1`.

- SHA-256: pinned by `aion-check` (`VK_XML_SHA256` in its policy), which fails on one changed byte
- Upstream: <https://github.com/KhronosGroup/Vulkan-Docs> (`xml/vk.xml`, tag `v1.4.363`)

## License

`vk.xml` is Copyright 2015-2026 The Khronos Group Inc. and is licensed
`SPDX-License-Identifier: Apache-2.0 OR MIT`, as stated in the comment at the
top of the file, which is kept unchanged. The code in `pkg/vk/generated/` is
derived from it by `aion.vk.gen` and carries the same license terms.

## Updating

1. Replace `vk.xml` with the new registry, update the version above and the
   digest `aion-check` pins (an owner decision).
2. Run `blood run pkg/vkgen` from the repository root.
3. Review the diff of `pkg/vk/generated/`.
4. Record the layouts and values of the new C headers in
   `pkg/vk/layout_tests.blood` and `pkg/vkgen/generate_tests.blood`
   (see [Vulkan bindings](../../../docs/VulkanBindings.md)).

The build reads neither the system copy of the registry nor the generator. Only
the checked-in output is compiled.
