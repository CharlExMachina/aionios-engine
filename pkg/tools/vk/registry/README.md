# Pinned Vulkan registry

`vk.xml` is the Khronos Vulkan API Registry, **version 1.4.363**, unchanged, from `xml/vk.xml` of <https://github.com/KhronosGroup/Vulkan-Docs> at the tag `v1.4.363`.

It is Copyright 2015-2026 The Khronos Group Inc. and licensed `SPDX-License-Identifier: Apache-2.0 OR MIT`, as the comment at its top says. The code in `pkg/gpu/vk/generated/` is made from it by `aion.tools.vk` and carries the same licence.

To update it, replace the file, change the version here and `VK_XML_SHA256` in the policy of `aion.tools.check`, and run `blood run aion.tools.vk.main` from the root of the repository. Then compare the size, the alignment and the field offsets of every changed record with those that a C program prints from the new Vulkan headers. Nothing else notices a record that Blood lays out differently.
