use crate::*;

vk_bitmask!(VkFramebufferCreateFlags: VkFlags);
impl VkFramebufferCreateFlags {
    pub const IMAGELESS: Self = Self(0x1);
}
pub type VkFramebufferCreateFlagBits = VkFramebufferCreateFlags;
vk_bitmask!(VkQueryPoolCreateFlags: VkFlags);
pub type VkQueryPoolCreateFlagBits = VkQueryPoolCreateFlags;
vk_bitmask!(VkRenderPassCreateFlags: VkFlags);
pub type VkRenderPassCreateFlagBits = VkRenderPassCreateFlags;
vk_bitmask!(VkSamplerCreateFlags: VkFlags);
pub type VkSamplerCreateFlagBits = VkSamplerCreateFlags;
vk_bitmask!(VkPipelineLayoutCreateFlags: VkFlags);
pub type VkPipelineLayoutCreateFlagBits = VkPipelineLayoutCreateFlags;
vk_bitmask!(VkPipelineCacheCreateFlags: VkFlags);
impl VkPipelineCacheCreateFlags {
    pub const EXTERNALLY_SYNCHRONIZED: Self = Self(0x1);
}
pub type VkPipelineCacheCreateFlagBits = VkPipelineCacheCreateFlags;
vk_bitmask!(VkPipelineDepthStencilStateCreateFlags: VkFlags);
pub type VkPipelineDepthStencilStateCreateFlagBits = VkPipelineDepthStencilStateCreateFlags;
vk_bitmask!(VkPipelineDynamicStateCreateFlags: VkFlags);
vk_bitmask!(VkPipelineColorBlendStateCreateFlags: VkFlags);
pub type VkPipelineColorBlendStateCreateFlagBits = VkPipelineColorBlendStateCreateFlags;
vk_bitmask!(VkPipelineMultisampleStateCreateFlags: VkFlags);
vk_bitmask!(VkPipelineRasterizationStateCreateFlags: VkFlags);
vk_bitmask!(VkPipelineViewportStateCreateFlags: VkFlags);
vk_bitmask!(VkPipelineTessellationStateCreateFlags: VkFlags);
vk_bitmask!(VkPipelineInputAssemblyStateCreateFlags: VkFlags);
vk_bitmask!(VkPipelineVertexInputStateCreateFlags: VkFlags);
vk_bitmask!(VkPipelineShaderStageCreateFlags: VkFlags);
impl VkPipelineShaderStageCreateFlags {
    pub const ALLOW_VARYING_SUBGROUP_SIZE: Self = Self(0x1);
    pub const REQUIRE_FULL_SUBGROUPS: Self = Self(0x2);
}
pub type VkPipelineShaderStageCreateFlagBits = VkPipelineShaderStageCreateFlags;
vk_bitmask!(VkDescriptorSetLayoutCreateFlags: VkFlags);
impl VkDescriptorSetLayoutCreateFlags {
    pub const UPDATE_AFTER_BIND_POOL: Self = Self(0x2);
    pub const PUSH_DESCRIPTOR: Self = Self(0x1);
}
pub type VkDescriptorSetLayoutCreateFlagBits = VkDescriptorSetLayoutCreateFlags;
vk_bitmask!(VkBufferViewCreateFlags: VkFlags);
vk_bitmask!(VkInstanceCreateFlags: VkFlags);
pub type VkInstanceCreateFlagBits = VkInstanceCreateFlags;
vk_bitmask!(VkDeviceCreateFlags: VkFlags);
vk_bitmask!(VkDeviceQueueCreateFlags: VkFlags);
impl VkDeviceQueueCreateFlags {
    pub const PROTECTED: Self = Self(0x1);
}
pub type VkDeviceQueueCreateFlagBits = VkDeviceQueueCreateFlags;
vk_bitmask!(VkQueueFlags: VkFlags);
impl VkQueueFlags {
    pub const GRAPHICS: Self = Self(0x1);
    pub const COMPUTE: Self = Self(0x2);
    pub const TRANSFER: Self = Self(0x4);
    pub const SPARSE_BINDING: Self = Self(0x8);
    pub const PROTECTED: Self = Self(0x10);
}
pub type VkQueueFlagBits = VkQueueFlags;
vk_bitmask!(VkMemoryPropertyFlags: VkFlags);
impl VkMemoryPropertyFlags {
    pub const DEVICE_LOCAL: Self = Self(0x1);
    pub const HOST_VISIBLE: Self = Self(0x2);
    pub const HOST_COHERENT: Self = Self(0x4);
    pub const HOST_CACHED: Self = Self(0x8);
    pub const LAZILY_ALLOCATED: Self = Self(0x10);
    pub const PROTECTED: Self = Self(0x20);
}
pub type VkMemoryPropertyFlagBits = VkMemoryPropertyFlags;
vk_bitmask!(VkMemoryHeapFlags: VkFlags);
impl VkMemoryHeapFlags {
    pub const DEVICE_LOCAL: Self = Self(0x1);
    pub const MULTI_INSTANCE: Self = Self(0x2);
}
pub type VkMemoryHeapFlagBits = VkMemoryHeapFlags;
vk_bitmask!(VkAccessFlags: VkFlags);
impl VkAccessFlags {
    pub const INDIRECT_COMMAND_READ: Self = Self(0x1);
    pub const INDEX_READ: Self = Self(0x2);
    pub const VERTEX_ATTRIBUTE_READ: Self = Self(0x4);
    pub const UNIFORM_READ: Self = Self(0x8);
    pub const INPUT_ATTACHMENT_READ: Self = Self(0x10);
    pub const SHADER_READ: Self = Self(0x20);
    pub const SHADER_WRITE: Self = Self(0x40);
    pub const COLOR_ATTACHMENT_READ: Self = Self(0x80);
    pub const COLOR_ATTACHMENT_WRITE: Self = Self(0x100);
    pub const DEPTH_STENCIL_ATTACHMENT_READ: Self = Self(0x200);
    pub const DEPTH_STENCIL_ATTACHMENT_WRITE: Self = Self(0x400);
    pub const TRANSFER_READ: Self = Self(0x800);
    pub const TRANSFER_WRITE: Self = Self(0x1000);
    pub const HOST_READ: Self = Self(0x2000);
    pub const HOST_WRITE: Self = Self(0x4000);
    pub const MEMORY_READ: Self = Self(0x8000);
    pub const MEMORY_WRITE: Self = Self(0x10000);
    pub const NONE: Self = Self(0x0);
    pub const ACCELERATION_STRUCTURE_READ_BIT_KHR: Self = Self(0x200000);
    pub const ACCELERATION_STRUCTURE_WRITE_BIT_KHR: Self = Self(0x400000);
}
pub type VkAccessFlagBits = VkAccessFlags;
vk_bitmask!(VkBufferUsageFlags: VkFlags);
impl VkBufferUsageFlags {
    pub const TRANSFER_SRC: Self = Self(0x1);
    pub const TRANSFER_DST: Self = Self(0x2);
    pub const UNIFORM_TEXEL_BUFFER: Self = Self(0x4);
    pub const STORAGE_TEXEL_BUFFER: Self = Self(0x8);
    pub const UNIFORM_BUFFER: Self = Self(0x10);
    pub const STORAGE_BUFFER: Self = Self(0x20);
    pub const INDEX_BUFFER: Self = Self(0x40);
    pub const VERTEX_BUFFER: Self = Self(0x80);
    pub const INDIRECT_BUFFER: Self = Self(0x100);
    pub const SHADER_DEVICE_ADDRESS: Self = Self(0x20000);
    pub const DESCRIPTOR_HEAP_BIT_EXT: Self = Self(0x10000000);
    pub const ACCELERATION_STRUCTURE_BUILD_INPUT_READ_ONLY_BIT_KHR: Self = Self(0x80000);
    pub const ACCELERATION_STRUCTURE_STORAGE_BIT_KHR: Self = Self(0x100000);
}
pub type VkBufferUsageFlagBits = VkBufferUsageFlags;
vk_bitmask!(VkBufferCreateFlags: VkFlags);
impl VkBufferCreateFlags {
    pub const SPARSE_BINDING: Self = Self(0x1);
    pub const SPARSE_RESIDENCY: Self = Self(0x2);
    pub const SPARSE_ALIASED: Self = Self(0x4);
    pub const PROTECTED: Self = Self(0x8);
    pub const DEVICE_ADDRESS_CAPTURE_REPLAY: Self = Self(0x10);
}
pub type VkBufferCreateFlagBits = VkBufferCreateFlags;
vk_bitmask!(VkShaderStageFlags: VkFlags);
impl VkShaderStageFlags {
    pub const VERTEX: Self = Self(0x1);
    pub const TESSELLATION_CONTROL: Self = Self(0x2);
    pub const TESSELLATION_EVALUATION: Self = Self(0x4);
    pub const GEOMETRY: Self = Self(0x8);
    pub const FRAGMENT: Self = Self(0x10);
    pub const COMPUTE: Self = Self(0x20);
    pub const ALL_GRAPHICS: Self = Self(0x1f);
    pub const ALL: Self = Self(0x7fffffff);
    pub const TASK_BIT_EXT: Self = Self(0x40);
    pub const MESH_BIT_EXT: Self = Self(0x80);
}
pub type VkShaderStageFlagBits = VkShaderStageFlags;
vk_bitmask!(VkImageUsageFlags: VkFlags);
impl VkImageUsageFlags {
    pub const TRANSFER_SRC: Self = Self(0x1);
    pub const TRANSFER_DST: Self = Self(0x2);
    pub const SAMPLED: Self = Self(0x4);
    pub const STORAGE: Self = Self(0x8);
    pub const COLOR_ATTACHMENT: Self = Self(0x10);
    pub const DEPTH_STENCIL_ATTACHMENT: Self = Self(0x20);
    pub const TRANSIENT_ATTACHMENT: Self = Self(0x40);
    pub const INPUT_ATTACHMENT: Self = Self(0x80);
    pub const HOST_TRANSFER: Self = Self(0x400000);
}
pub type VkImageUsageFlagBits = VkImageUsageFlags;
vk_bitmask!(VkImageCreateFlags: VkFlags);
impl VkImageCreateFlags {
    pub const SPARSE_BINDING: Self = Self(0x1);
    pub const SPARSE_RESIDENCY: Self = Self(0x2);
    pub const SPARSE_ALIASED: Self = Self(0x4);
    pub const MUTABLE_FORMAT: Self = Self(0x8);
    pub const CUBE_COMPATIBLE: Self = Self(0x10);
    pub const ALIAS: Self = Self(0x400);
    pub const SPLIT_INSTANCE_BIND_REGIONS: Self = Self(0x40);
    pub const CREATE_2D_ARRAY_COMPATIBLE: Self = Self(0x20);
    pub const BLOCK_TEXEL_VIEW_COMPATIBLE: Self = Self(0x80);
    pub const EXTENDED_USAGE: Self = Self(0x100);
    pub const PROTECTED: Self = Self(0x800);
    pub const DISJOINT: Self = Self(0x200);
    pub const DESCRIPTOR_HEAP_CAPTURE_REPLAY_BIT_EXT: Self = Self(0x10000);
}
pub type VkImageCreateFlagBits = VkImageCreateFlags;
vk_bitmask!(VkImageViewCreateFlags: VkFlags);
pub type VkImageViewCreateFlagBits = VkImageViewCreateFlags;
vk_bitmask!(VkPipelineCreateFlags: VkFlags);
impl VkPipelineCreateFlags {
    pub const DISABLE_OPTIMIZATION: Self = Self(0x1);
    pub const ALLOW_DERIVATIVES: Self = Self(0x2);
    pub const DERIVATIVE: Self = Self(0x4);
    pub const DISPATCH_BASE: Self = Self(0x10);
    pub const VIEW_INDEX_FROM_DEVICE_INDEX: Self = Self(0x8);
    pub const FAIL_ON_PIPELINE_COMPILE_REQUIRED: Self = Self(0x100);
    pub const EARLY_RETURN_ON_FAILURE: Self = Self(0x200);
    pub const NO_PROTECTED_ACCESS: Self = Self(0x8000000);
    pub const PROTECTED_ACCESS_ONLY: Self = Self(0x40000000);
}
pub type VkPipelineCreateFlagBits = VkPipelineCreateFlags;
vk_bitmask!(VkColorComponentFlags: VkFlags);
impl VkColorComponentFlags {
    pub const R: Self = Self(0x1);
    pub const G: Self = Self(0x2);
    pub const B: Self = Self(0x4);
    pub const A: Self = Self(0x8);
}
pub type VkColorComponentFlagBits = VkColorComponentFlags;
vk_bitmask!(VkFenceCreateFlags: VkFlags);
impl VkFenceCreateFlags {
    pub const SIGNALED: Self = Self(0x1);
}
pub type VkFenceCreateFlagBits = VkFenceCreateFlags;
vk_bitmask!(VkSemaphoreCreateFlags: VkFlags);
vk_bitmask!(VkFormatFeatureFlags: VkFlags);
impl VkFormatFeatureFlags {
    pub const SAMPLED_IMAGE: Self = Self(0x1);
    pub const STORAGE_IMAGE: Self = Self(0x2);
    pub const STORAGE_IMAGE_ATOMIC: Self = Self(0x4);
    pub const UNIFORM_TEXEL_BUFFER: Self = Self(0x8);
    pub const STORAGE_TEXEL_BUFFER: Self = Self(0x10);
    pub const STORAGE_TEXEL_BUFFER_ATOMIC: Self = Self(0x20);
    pub const VERTEX_BUFFER: Self = Self(0x40);
    pub const COLOR_ATTACHMENT: Self = Self(0x80);
    pub const COLOR_ATTACHMENT_BLEND: Self = Self(0x100);
    pub const DEPTH_STENCIL_ATTACHMENT: Self = Self(0x200);
    pub const BLIT_SRC: Self = Self(0x400);
    pub const BLIT_DST: Self = Self(0x800);
    pub const SAMPLED_IMAGE_FILTER_LINEAR: Self = Self(0x1000);
    pub const TRANSFER_SRC: Self = Self(0x4000);
    pub const TRANSFER_DST: Self = Self(0x8000);
    pub const MIDPOINT_CHROMA_SAMPLES: Self = Self(0x20000);
    pub const SAMPLED_IMAGE_YCBCR_CONVERSION_LINEAR_FILTER: Self = Self(0x40000);
    pub const SAMPLED_IMAGE_YCBCR_CONVERSION_SEPARATE_RECONSTRUCTION_FILTER: Self = Self(0x80000);
    pub const SAMPLED_IMAGE_YCBCR_CONVERSION_CHROMA_RECONSTRUCTION_EXPLICIT: Self = Self(0x100000);
    pub const SAMPLED_IMAGE_YCBCR_CONVERSION_CHROMA_RECONSTRUCTION_EXPLICIT_FORCEABLE: Self = Self(0x200000);
    pub const DISJOINT: Self = Self(0x400000);
    pub const COSITED_CHROMA_SAMPLES: Self = Self(0x800000);
    pub const SAMPLED_IMAGE_FILTER_MINMAX: Self = Self(0x10000);
    pub const ACCELERATION_STRUCTURE_VERTEX_BUFFER_BIT_KHR: Self = Self(0x20000000);
}
pub type VkFormatFeatureFlagBits = VkFormatFeatureFlags;
vk_bitmask!(VkQueryControlFlags: VkFlags);
impl VkQueryControlFlags {
    pub const PRECISE: Self = Self(0x1);
}
pub type VkQueryControlFlagBits = VkQueryControlFlags;
vk_bitmask!(VkQueryResultFlags: VkFlags);
impl VkQueryResultFlags {
    pub const RESULT_64: Self = Self(0x1);
    pub const WAIT: Self = Self(0x2);
    pub const WITH_AVAILABILITY: Self = Self(0x4);
    pub const PARTIAL: Self = Self(0x8);
}
pub type VkQueryResultFlagBits = VkQueryResultFlags;
vk_bitmask!(VkShaderModuleCreateFlags: VkFlags);
vk_bitmask!(VkEventCreateFlags: VkFlags);
impl VkEventCreateFlags {
    pub const DEVICE_ONLY: Self = Self(0x1);
}
pub type VkEventCreateFlagBits = VkEventCreateFlags;
vk_bitmask!(VkCommandPoolCreateFlags: VkFlags);
impl VkCommandPoolCreateFlags {
    pub const TRANSIENT: Self = Self(0x1);
    pub const RESET_COMMAND_BUFFER: Self = Self(0x2);
    pub const PROTECTED: Self = Self(0x4);
}
pub type VkCommandPoolCreateFlagBits = VkCommandPoolCreateFlags;
vk_bitmask!(VkCommandPoolResetFlags: VkFlags);
impl VkCommandPoolResetFlags {
    pub const RELEASE_RESOURCES: Self = Self(0x1);
}
pub type VkCommandPoolResetFlagBits = VkCommandPoolResetFlags;
vk_bitmask!(VkCommandBufferResetFlags: VkFlags);
impl VkCommandBufferResetFlags {
    pub const RELEASE_RESOURCES: Self = Self(0x1);
}
pub type VkCommandBufferResetFlagBits = VkCommandBufferResetFlags;
vk_bitmask!(VkCommandBufferUsageFlags: VkFlags);
impl VkCommandBufferUsageFlags {
    pub const ONE_TIME_SUBMIT: Self = Self(0x1);
    pub const RENDER_PASS_CONTINUE: Self = Self(0x2);
    pub const SIMULTANEOUS_USE: Self = Self(0x4);
}
pub type VkCommandBufferUsageFlagBits = VkCommandBufferUsageFlags;
vk_bitmask!(VkQueryPipelineStatisticFlags: VkFlags);
impl VkQueryPipelineStatisticFlags {
    pub const INPUT_ASSEMBLY_VERTICES: Self = Self(0x1);
    pub const INPUT_ASSEMBLY_PRIMITIVES: Self = Self(0x2);
    pub const VERTEX_SHADER_INVOCATIONS: Self = Self(0x4);
    pub const GEOMETRY_SHADER_INVOCATIONS: Self = Self(0x8);
    pub const GEOMETRY_SHADER_PRIMITIVES: Self = Self(0x10);
    pub const CLIPPING_INVOCATIONS: Self = Self(0x20);
    pub const CLIPPING_PRIMITIVES: Self = Self(0x40);
    pub const FRAGMENT_SHADER_INVOCATIONS: Self = Self(0x80);
    pub const TESSELLATION_CONTROL_SHADER_PATCHES: Self = Self(0x100);
    pub const TESSELLATION_EVALUATION_SHADER_INVOCATIONS: Self = Self(0x200);
    pub const COMPUTE_SHADER_INVOCATIONS: Self = Self(0x400);
    pub const TASK_SHADER_INVOCATIONS_BIT_EXT: Self = Self(0x800);
    pub const MESH_SHADER_INVOCATIONS_BIT_EXT: Self = Self(0x1000);
}
pub type VkQueryPipelineStatisticFlagBits = VkQueryPipelineStatisticFlags;
vk_bitmask!(VkMemoryMapFlags: VkFlags);
pub type VkMemoryMapFlagBits = VkMemoryMapFlags;
vk_bitmask!(VkMemoryUnmapFlags: VkFlags);
pub type VkMemoryUnmapFlagBits = VkMemoryUnmapFlags;
vk_bitmask!(VkImageAspectFlags: VkFlags);
impl VkImageAspectFlags {
    pub const COLOR: Self = Self(0x1);
    pub const DEPTH: Self = Self(0x2);
    pub const STENCIL: Self = Self(0x4);
    pub const METADATA: Self = Self(0x8);
    pub const PLANE_0: Self = Self(0x10);
    pub const PLANE_1: Self = Self(0x20);
    pub const PLANE_2: Self = Self(0x40);
    pub const NONE: Self = Self(0x0);
    pub const MEMORY_PLANE_0_BIT_EXT: Self = Self(0x80);
    pub const MEMORY_PLANE_1_BIT_EXT: Self = Self(0x100);
    pub const MEMORY_PLANE_2_BIT_EXT: Self = Self(0x200);
    pub const MEMORY_PLANE_3_BIT_EXT: Self = Self(0x400);
}
pub type VkImageAspectFlagBits = VkImageAspectFlags;
vk_bitmask!(VkSparseMemoryBindFlags: VkFlags);
impl VkSparseMemoryBindFlags {
    pub const METADATA: Self = Self(0x1);
}
pub type VkSparseMemoryBindFlagBits = VkSparseMemoryBindFlags;
vk_bitmask!(VkSparseImageFormatFlags: VkFlags);
impl VkSparseImageFormatFlags {
    pub const SINGLE_MIPTAIL: Self = Self(0x1);
    pub const ALIGNED_MIP_SIZE: Self = Self(0x2);
    pub const NONSTANDARD_BLOCK_SIZE: Self = Self(0x4);
}
pub type VkSparseImageFormatFlagBits = VkSparseImageFormatFlags;
vk_bitmask!(VkSubpassDescriptionFlags: VkFlags);
pub type VkSubpassDescriptionFlagBits = VkSubpassDescriptionFlags;
vk_bitmask!(VkPipelineStageFlags: VkFlags);
impl VkPipelineStageFlags {
    pub const TOP_OF_PIPE: Self = Self(0x1);
    pub const DRAW_INDIRECT: Self = Self(0x2);
    pub const VERTEX_INPUT: Self = Self(0x4);
    pub const VERTEX_SHADER: Self = Self(0x8);
    pub const TESSELLATION_CONTROL_SHADER: Self = Self(0x10);
    pub const TESSELLATION_EVALUATION_SHADER: Self = Self(0x20);
    pub const GEOMETRY_SHADER: Self = Self(0x40);
    pub const FRAGMENT_SHADER: Self = Self(0x80);
    pub const EARLY_FRAGMENT_TESTS: Self = Self(0x100);
    pub const LATE_FRAGMENT_TESTS: Self = Self(0x200);
    pub const COLOR_ATTACHMENT_OUTPUT: Self = Self(0x400);
    pub const COMPUTE_SHADER: Self = Self(0x800);
    pub const TRANSFER: Self = Self(0x1000);
    pub const BOTTOM_OF_PIPE: Self = Self(0x2000);
    pub const HOST: Self = Self(0x4000);
    pub const ALL_GRAPHICS: Self = Self(0x8000);
    pub const ALL_COMMANDS: Self = Self(0x10000);
    pub const NONE: Self = Self(0x0);
    pub const TASK_SHADER_BIT_EXT: Self = Self(0x80000);
    pub const MESH_SHADER_BIT_EXT: Self = Self(0x100000);
    pub const ACCELERATION_STRUCTURE_BUILD_BIT_KHR: Self = Self(0x2000000);
}
pub type VkPipelineStageFlagBits = VkPipelineStageFlags;
vk_bitmask!(VkSampleCountFlags: VkFlags);
impl VkSampleCountFlags {
    pub const COUNT_1: Self = Self(0x1);
    pub const COUNT_2: Self = Self(0x2);
    pub const COUNT_4: Self = Self(0x4);
    pub const COUNT_8: Self = Self(0x8);
    pub const COUNT_16: Self = Self(0x10);
    pub const COUNT_32: Self = Self(0x20);
    pub const COUNT_64: Self = Self(0x40);
}
pub type VkSampleCountFlagBits = VkSampleCountFlags;
vk_bitmask!(VkAttachmentDescriptionFlags: VkFlags);
impl VkAttachmentDescriptionFlags {
    pub const MAY_ALIAS: Self = Self(0x1);
}
pub type VkAttachmentDescriptionFlagBits = VkAttachmentDescriptionFlags;
vk_bitmask!(VkStencilFaceFlags: VkFlags);
impl VkStencilFaceFlags {
    pub const FRONT: Self = Self(0x1);
    pub const BACK: Self = Self(0x2);
    pub const FRONT_AND_BACK: Self = Self(0x3);
    pub const STENCIL_FRONT_AND_BACK: Self = Self::FRONT_AND_BACK;
}
pub type VkStencilFaceFlagBits = VkStencilFaceFlags;
vk_bitmask!(VkCullModeFlags: VkFlags);
impl VkCullModeFlags {
    pub const NONE: Self = Self(0x0);
    pub const FRONT: Self = Self(0x1);
    pub const BACK: Self = Self(0x2);
    pub const FRONT_AND_BACK: Self = Self(0x3);
}
pub type VkCullModeFlagBits = VkCullModeFlags;
vk_bitmask!(VkDescriptorPoolCreateFlags: VkFlags);
impl VkDescriptorPoolCreateFlags {
    pub const FREE_DESCRIPTOR_SET: Self = Self(0x1);
    pub const UPDATE_AFTER_BIND: Self = Self(0x2);
}
pub type VkDescriptorPoolCreateFlagBits = VkDescriptorPoolCreateFlags;
vk_bitmask!(VkDescriptorPoolResetFlags: VkFlags);
vk_bitmask!(VkDependencyFlags: VkFlags);
impl VkDependencyFlags {
    pub const BY_REGION: Self = Self(0x1);
    pub const DEVICE_GROUP: Self = Self(0x4);
    pub const VIEW_LOCAL: Self = Self(0x2);
}
pub type VkDependencyFlagBits = VkDependencyFlags;
vk_bitmask!(VkSubgroupFeatureFlags: VkFlags);
impl VkSubgroupFeatureFlags {
    pub const BASIC: Self = Self(0x1);
    pub const VOTE: Self = Self(0x2);
    pub const ARITHMETIC: Self = Self(0x4);
    pub const BALLOT: Self = Self(0x8);
    pub const SHUFFLE: Self = Self(0x10);
    pub const SHUFFLE_RELATIVE: Self = Self(0x20);
    pub const CLUSTERED: Self = Self(0x40);
    pub const QUAD: Self = Self(0x80);
    pub const ROTATE: Self = Self(0x200);
    pub const ROTATE_CLUSTERED: Self = Self(0x400);
}
pub type VkSubgroupFeatureFlagBits = VkSubgroupFeatureFlags;
vk_bitmask!(VkGeometryFlagsKHR: VkFlags);
impl VkGeometryFlagsKHR {
    pub const OPAQUE: Self = Self(0x1);
    pub const NO_DUPLICATE_ANY_HIT_INVOCATION: Self = Self(0x2);
}
pub type VkGeometryFlagBitsKHR = VkGeometryFlagsKHR;
vk_bitmask!(VkGeometryInstanceFlagsKHR: VkFlags);
impl VkGeometryInstanceFlagsKHR {
    pub const TRIANGLE_FACING_CULL_DISABLE: Self = Self(0x1);
    pub const TRIANGLE_FLIP_FACING: Self = Self(0x2);
    pub const FORCE_OPAQUE: Self = Self(0x4);
    pub const FORCE_NO_OPAQUE: Self = Self(0x8);
    pub const TRIANGLE_FRONT_COUNTERCLOCKWISE: Self = Self::TRIANGLE_FLIP_FACING;
}
pub type VkGeometryInstanceFlagBitsKHR = VkGeometryInstanceFlagsKHR;
vk_bitmask!(VkBuildAccelerationStructureFlagsKHR: VkFlags);
impl VkBuildAccelerationStructureFlagsKHR {
    pub const ALLOW_UPDATE: Self = Self(0x1);
    pub const ALLOW_COMPACTION: Self = Self(0x2);
    pub const PREFER_FAST_TRACE: Self = Self(0x4);
    pub const PREFER_FAST_BUILD: Self = Self(0x8);
    pub const LOW_MEMORY: Self = Self(0x10);
}
pub type VkBuildAccelerationStructureFlagBitsKHR = VkBuildAccelerationStructureFlagsKHR;
vk_bitmask!(VkPrivateDataSlotCreateFlags: VkFlags);
pub type VkPrivateDataSlotCreateFlagBits = VkPrivateDataSlotCreateFlags;
vk_bitmask!(VkAccelerationStructureCreateFlagsKHR: VkFlags);
impl VkAccelerationStructureCreateFlagsKHR {
    pub const DEVICE_ADDRESS_CAPTURE_REPLAY: Self = Self(0x1);
}
pub type VkAccelerationStructureCreateFlagBitsKHR = VkAccelerationStructureCreateFlagsKHR;
vk_bitmask!(VkDescriptorUpdateTemplateCreateFlags: VkFlags);
vk_bitmask!(VkPipelineCreationFeedbackFlags: VkFlags);
impl VkPipelineCreationFeedbackFlags {
    pub const VALID: Self = Self(0x1);
    pub const APPLICATION_PIPELINE_CACHE_HIT: Self = Self(0x2);
    pub const BASE_PIPELINE_ACCELERATION: Self = Self(0x4);
}
pub type VkPipelineCreationFeedbackFlagBits = VkPipelineCreationFeedbackFlags;
vk_bitmask!(VkSemaphoreWaitFlags: VkFlags);
impl VkSemaphoreWaitFlags {
    pub const ANY: Self = Self(0x1);
}
pub type VkSemaphoreWaitFlagBits = VkSemaphoreWaitFlags;
vk_bitmask!(VkAccessFlags2: VkFlags64);
impl VkAccessFlags2 {
    pub const NONE: Self = Self(0x0);
    pub const INDIRECT_COMMAND_READ: Self = Self(0x1);
    pub const INDEX_READ: Self = Self(0x2);
    pub const VERTEX_ATTRIBUTE_READ: Self = Self(0x4);
    pub const UNIFORM_READ: Self = Self(0x8);
    pub const INPUT_ATTACHMENT_READ: Self = Self(0x10);
    pub const SHADER_READ: Self = Self(0x20);
    pub const SHADER_WRITE: Self = Self(0x40);
    pub const COLOR_ATTACHMENT_READ: Self = Self(0x80);
    pub const COLOR_ATTACHMENT_WRITE: Self = Self(0x100);
    pub const DEPTH_STENCIL_ATTACHMENT_READ: Self = Self(0x200);
    pub const DEPTH_STENCIL_ATTACHMENT_WRITE: Self = Self(0x400);
    pub const TRANSFER_READ: Self = Self(0x800);
    pub const TRANSFER_WRITE: Self = Self(0x1000);
    pub const HOST_READ: Self = Self(0x2000);
    pub const HOST_WRITE: Self = Self(0x4000);
    pub const MEMORY_READ: Self = Self(0x8000);
    pub const MEMORY_WRITE: Self = Self(0x10000);
    pub const SHADER_SAMPLED_READ: Self = Self(0x100000000);
    pub const SHADER_STORAGE_READ: Self = Self(0x200000000);
    pub const SHADER_STORAGE_WRITE: Self = Self(0x400000000);
    pub const SAMPLER_HEAP_READ_BIT_EXT: Self = Self(0x200000000000000);
    pub const RESOURCE_HEAP_READ_BIT_EXT: Self = Self(0x400000000000000);
    pub const ACCELERATION_STRUCTURE_READ_BIT_KHR: Self = Self(0x200000);
    pub const ACCELERATION_STRUCTURE_WRITE_BIT_KHR: Self = Self(0x400000);
}
pub type VkAccessFlagBits2 = VkAccessFlags2;
vk_bitmask!(VkPipelineStageFlags2: VkFlags64);
impl VkPipelineStageFlags2 {
    pub const NONE: Self = Self(0x0);
    pub const TOP_OF_PIPE: Self = Self(0x1);
    pub const DRAW_INDIRECT: Self = Self(0x2);
    pub const VERTEX_INPUT: Self = Self(0x4);
    pub const VERTEX_SHADER: Self = Self(0x8);
    pub const TESSELLATION_CONTROL_SHADER: Self = Self(0x10);
    pub const TESSELLATION_EVALUATION_SHADER: Self = Self(0x20);
    pub const GEOMETRY_SHADER: Self = Self(0x40);
    pub const FRAGMENT_SHADER: Self = Self(0x80);
    pub const EARLY_FRAGMENT_TESTS: Self = Self(0x100);
    pub const LATE_FRAGMENT_TESTS: Self = Self(0x200);
    pub const COLOR_ATTACHMENT_OUTPUT: Self = Self(0x400);
    pub const COMPUTE_SHADER: Self = Self(0x800);
    pub const ALL_TRANSFER: Self = Self(0x1000);
    pub const TRANSFER: Self = Self::ALL_TRANSFER;
    pub const BOTTOM_OF_PIPE: Self = Self(0x2000);
    pub const HOST: Self = Self(0x4000);
    pub const ALL_GRAPHICS: Self = Self(0x8000);
    pub const ALL_COMMANDS: Self = Self(0x10000);
    pub const COPY: Self = Self(0x100000000);
    pub const RESOLVE: Self = Self(0x200000000);
    pub const BLIT: Self = Self(0x400000000);
    pub const CLEAR: Self = Self(0x800000000);
    pub const INDEX_INPUT: Self = Self(0x1000000000);
    pub const VERTEX_ATTRIBUTE_INPUT: Self = Self(0x2000000000);
    pub const PRE_RASTERIZATION_SHADERS: Self = Self(0x4000000000);
    pub const ACCELERATION_STRUCTURE_BUILD_BIT_KHR: Self = Self(0x2000000);
    pub const TASK_SHADER_BIT_EXT: Self = Self(0x80000);
    pub const MESH_SHADER_BIT_EXT: Self = Self(0x100000);
}
pub type VkPipelineStageFlagBits2 = VkPipelineStageFlags2;
vk_bitmask!(VkFormatFeatureFlags2: VkFlags64);
impl VkFormatFeatureFlags2 {
    pub const SAMPLED_IMAGE: Self = Self(0x1);
    pub const STORAGE_IMAGE: Self = Self(0x2);
    pub const STORAGE_IMAGE_ATOMIC: Self = Self(0x4);
    pub const UNIFORM_TEXEL_BUFFER: Self = Self(0x8);
    pub const STORAGE_TEXEL_BUFFER: Self = Self(0x10);
    pub const STORAGE_TEXEL_BUFFER_ATOMIC: Self = Self(0x20);
    pub const VERTEX_BUFFER: Self = Self(0x40);
    pub const COLOR_ATTACHMENT: Self = Self(0x80);
    pub const COLOR_ATTACHMENT_BLEND: Self = Self(0x100);
    pub const DEPTH_STENCIL_ATTACHMENT: Self = Self(0x200);
    pub const BLIT_SRC: Self = Self(0x400);
    pub const BLIT_DST: Self = Self(0x800);
    pub const SAMPLED_IMAGE_FILTER_LINEAR: Self = Self(0x1000);
    pub const TRANSFER_SRC: Self = Self(0x4000);
    pub const TRANSFER_DST: Self = Self(0x8000);
    pub const SAMPLED_IMAGE_FILTER_MINMAX: Self = Self(0x10000);
    pub const MIDPOINT_CHROMA_SAMPLES: Self = Self(0x20000);
    pub const SAMPLED_IMAGE_YCBCR_CONVERSION_LINEAR_FILTER: Self = Self(0x40000);
    pub const SAMPLED_IMAGE_YCBCR_CONVERSION_SEPARATE_RECONSTRUCTION_FILTER: Self = Self(0x80000);
    pub const SAMPLED_IMAGE_YCBCR_CONVERSION_CHROMA_RECONSTRUCTION_EXPLICIT: Self = Self(0x100000);
    pub const SAMPLED_IMAGE_YCBCR_CONVERSION_CHROMA_RECONSTRUCTION_EXPLICIT_FORCEABLE: Self = Self(0x200000);
    pub const DISJOINT: Self = Self(0x400000);
    pub const COSITED_CHROMA_SAMPLES: Self = Self(0x800000);
    pub const STORAGE_READ_WITHOUT_FORMAT: Self = Self(0x80000000);
    pub const STORAGE_WRITE_WITHOUT_FORMAT: Self = Self(0x100000000);
    pub const SAMPLED_IMAGE_DEPTH_COMPARISON: Self = Self(0x200000000);
    pub const SAMPLED_IMAGE_FILTER_CUBIC: Self = Self(0x2000);
    pub const HOST_IMAGE_TRANSFER: Self = Self(0x400000000000);
    pub const ACCELERATION_STRUCTURE_VERTEX_BUFFER_BIT_KHR: Self = Self(0x20000000);
}
pub type VkFormatFeatureFlagBits2 = VkFormatFeatureFlags2;
vk_bitmask!(VkRenderingFlags: VkFlags);
impl VkRenderingFlags {
    pub const CONTENTS_SECONDARY_COMMAND_BUFFERS: Self = Self(0x1);
    pub const SUSPENDING: Self = Self(0x2);
    pub const RESUMING: Self = Self(0x4);
}
pub type VkRenderingFlagBits = VkRenderingFlags;
vk_bitmask!(VkPipelineCreateFlags2: VkFlags64);
impl VkPipelineCreateFlags2 {
    pub const DISABLE_OPTIMIZATION: Self = Self(0x1);
    pub const ALLOW_DERIVATIVES: Self = Self(0x2);
    pub const DERIVATIVE: Self = Self(0x4);
    pub const VIEW_INDEX_FROM_DEVICE_INDEX: Self = Self(0x8);
    pub const DISPATCH_BASE: Self = Self(0x10);
    pub const FAIL_ON_PIPELINE_COMPILE_REQUIRED: Self = Self(0x100);
    pub const EARLY_RETURN_ON_FAILURE: Self = Self(0x200);
    pub const NO_PROTECTED_ACCESS: Self = Self(0x8000000);
    pub const PROTECTED_ACCESS_ONLY: Self = Self(0x40000000);
    pub const DESCRIPTOR_HEAP_BIT_EXT: Self = Self(0x1000000000);
    pub const CAPTURE_DATA_BIT_KHR: Self = Self(0x80000000);
}
pub type VkPipelineCreateFlagBits2 = VkPipelineCreateFlags2;
vk_bitmask!(VkBufferUsageFlags2: VkFlags64);
impl VkBufferUsageFlags2 {
    pub const TRANSFER_SRC: Self = Self(0x1);
    pub const TRANSFER_DST: Self = Self(0x2);
    pub const UNIFORM_TEXEL_BUFFER: Self = Self(0x4);
    pub const STORAGE_TEXEL_BUFFER: Self = Self(0x8);
    pub const UNIFORM_BUFFER: Self = Self(0x10);
    pub const STORAGE_BUFFER: Self = Self(0x20);
    pub const INDEX_BUFFER: Self = Self(0x40);
    pub const VERTEX_BUFFER: Self = Self(0x80);
    pub const INDIRECT_BUFFER: Self = Self(0x100);
    pub const SHADER_DEVICE_ADDRESS: Self = Self(0x20000);
    pub const DESCRIPTOR_HEAP_BIT_EXT: Self = Self(0x10000000);
    pub const ACCELERATION_STRUCTURE_BUILD_INPUT_READ_ONLY_BIT_KHR: Self = Self(0x80000);
    pub const ACCELERATION_STRUCTURE_STORAGE_BIT_KHR: Self = Self(0x100000);
}
pub type VkBufferUsageFlagBits2 = VkBufferUsageFlags2;
vk_bitmask!(VkTensorViewCreateFlagsARM: VkFlags64);
pub type VkTensorViewCreateFlagBitsARM = VkTensorViewCreateFlagsARM;
vk_bitmask!(VkSpirvResourceTypeFlagsEXT: VkFlags);
impl VkSpirvResourceTypeFlagsEXT {
    pub const ALL: Self = Self(0x7fffffff);
    pub const SAMPLER: Self = Self(0x1);
    pub const SAMPLED_IMAGE: Self = Self(0x2);
    pub const READ_ONLY_IMAGE: Self = Self(0x4);
    pub const READ_WRITE_IMAGE: Self = Self(0x8);
    pub const COMBINED_SAMPLED_IMAGE: Self = Self(0x10);
    pub const UNIFORM_BUFFER: Self = Self(0x20);
    pub const READ_ONLY_STORAGE_BUFFER: Self = Self(0x40);
    pub const READ_WRITE_STORAGE_BUFFER: Self = Self(0x80);
}
pub type VkSpirvResourceTypeFlagBitsEXT = VkSpirvResourceTypeFlagsEXT;
vk_bitmask!(VkCompositeAlphaFlagsKHR: VkFlags);
impl VkCompositeAlphaFlagsKHR {
    pub const OPAQUE: Self = Self(0x1);
    pub const PRE_MULTIPLIED: Self = Self(0x2);
    pub const POST_MULTIPLIED: Self = Self(0x4);
    pub const INHERIT: Self = Self(0x8);
}
pub type VkCompositeAlphaFlagBitsKHR = VkCompositeAlphaFlagsKHR;
vk_bitmask!(VkSurfaceTransformFlagsKHR: VkFlags);
impl VkSurfaceTransformFlagsKHR {
    pub const IDENTITY: Self = Self(0x1);
    pub const ROTATE_90: Self = Self(0x2);
    pub const ROTATE_180: Self = Self(0x4);
    pub const ROTATE_270: Self = Self(0x8);
    pub const HORIZONTAL_MIRROR: Self = Self(0x10);
    pub const HORIZONTAL_MIRROR_ROTATE_90: Self = Self(0x20);
    pub const HORIZONTAL_MIRROR_ROTATE_180: Self = Self(0x40);
    pub const HORIZONTAL_MIRROR_ROTATE_270: Self = Self(0x80);
    pub const INHERIT: Self = Self(0x100);
}
pub type VkSurfaceTransformFlagBitsKHR = VkSurfaceTransformFlagsKHR;
vk_bitmask!(VkSwapchainCreateFlagsKHR: VkFlags);
impl VkSwapchainCreateFlagsKHR {
    pub const SPLIT_INSTANCE_BIND_REGIONS: Self = Self(0x1);
    pub const PROTECTED: Self = Self(0x2);
    pub const DEFERRED_MEMORY_ALLOCATION: Self = Self(0x8);
    pub const DEFERRED_MEMORY_ALLOCATION_BIT_EXT: Self = Self::DEFERRED_MEMORY_ALLOCATION;
    pub const PRESENT_ID_2: Self = Self(0x40);
    pub const PRESENT_WAIT_2: Self = Self(0x80);
    pub const PRESENT_TIMING_BIT_EXT: Self = Self(0x200);
}
pub type VkSwapchainCreateFlagBitsKHR = VkSwapchainCreateFlagsKHR;
vk_bitmask!(VkWaylandSurfaceCreateFlagsKHR: VkFlags);
vk_bitmask!(VkPeerMemoryFeatureFlags: VkFlags);
impl VkPeerMemoryFeatureFlags {
    pub const COPY_SRC: Self = Self(0x1);
    pub const COPY_DST: Self = Self(0x2);
    pub const GENERIC_SRC: Self = Self(0x4);
    pub const GENERIC_DST: Self = Self(0x8);
}
pub type VkPeerMemoryFeatureFlagBits = VkPeerMemoryFeatureFlags;
vk_bitmask!(VkMemoryAllocateFlags: VkFlags);
impl VkMemoryAllocateFlags {
    pub const DEVICE_MASK: Self = Self(0x1);
    pub const DEVICE_ADDRESS: Self = Self(0x2);
    pub const DEVICE_ADDRESS_CAPTURE_REPLAY: Self = Self(0x4);
}
pub type VkMemoryAllocateFlagBits = VkMemoryAllocateFlags;
vk_bitmask!(VkDeviceGroupPresentModeFlagsKHR: VkFlags);
impl VkDeviceGroupPresentModeFlagsKHR {
    pub const LOCAL: Self = Self(0x1);
    pub const REMOTE: Self = Self(0x2);
    pub const SUM: Self = Self(0x4);
    pub const LOCAL_MULTI_DEVICE: Self = Self(0x8);
}
pub type VkDeviceGroupPresentModeFlagBitsKHR = VkDeviceGroupPresentModeFlagsKHR;
vk_bitmask!(VkCommandPoolTrimFlags: VkFlags);
vk_bitmask!(VkExternalMemoryHandleTypeFlags: VkFlags);
impl VkExternalMemoryHandleTypeFlags {
    pub const OPAQUE_FD: Self = Self(0x1);
    pub const OPAQUE_WIN32: Self = Self(0x2);
    pub const OPAQUE_WIN32_KMT: Self = Self(0x4);
    pub const D3D11_TEXTURE: Self = Self(0x8);
    pub const D3D11_TEXTURE_KMT: Self = Self(0x10);
    pub const D3D12_HEAP: Self = Self(0x20);
    pub const D3D12_RESOURCE: Self = Self(0x40);
    pub const DMA_BUF_BIT_EXT: Self = Self(0x200);
}
pub type VkExternalMemoryHandleTypeFlagBits = VkExternalMemoryHandleTypeFlags;
vk_bitmask!(VkExternalMemoryFeatureFlags: VkFlags);
impl VkExternalMemoryFeatureFlags {
    pub const DEDICATED_ONLY: Self = Self(0x1);
    pub const EXPORTABLE: Self = Self(0x2);
    pub const IMPORTABLE: Self = Self(0x4);
}
pub type VkExternalMemoryFeatureFlagBits = VkExternalMemoryFeatureFlags;
vk_bitmask!(VkExternalSemaphoreHandleTypeFlags: VkFlags);
impl VkExternalSemaphoreHandleTypeFlags {
    pub const OPAQUE_FD: Self = Self(0x1);
    pub const OPAQUE_WIN32: Self = Self(0x2);
    pub const OPAQUE_WIN32_KMT: Self = Self(0x4);
    pub const D3D12_FENCE: Self = Self(0x8);
    pub const D3D11_FENCE: Self = Self::D3D12_FENCE;
    pub const SYNC_FD: Self = Self(0x10);
}
pub type VkExternalSemaphoreHandleTypeFlagBits = VkExternalSemaphoreHandleTypeFlags;
vk_bitmask!(VkExternalSemaphoreFeatureFlags: VkFlags);
impl VkExternalSemaphoreFeatureFlags {
    pub const EXPORTABLE: Self = Self(0x1);
    pub const IMPORTABLE: Self = Self(0x2);
}
pub type VkExternalSemaphoreFeatureFlagBits = VkExternalSemaphoreFeatureFlags;
vk_bitmask!(VkSemaphoreImportFlags: VkFlags);
impl VkSemaphoreImportFlags {
    pub const TEMPORARY: Self = Self(0x1);
}
pub type VkSemaphoreImportFlagBits = VkSemaphoreImportFlags;
vk_bitmask!(VkExternalFenceHandleTypeFlags: VkFlags);
impl VkExternalFenceHandleTypeFlags {
    pub const OPAQUE_FD: Self = Self(0x1);
    pub const OPAQUE_WIN32: Self = Self(0x2);
    pub const OPAQUE_WIN32_KMT: Self = Self(0x4);
    pub const SYNC_FD: Self = Self(0x8);
}
pub type VkExternalFenceHandleTypeFlagBits = VkExternalFenceHandleTypeFlags;
vk_bitmask!(VkExternalFenceFeatureFlags: VkFlags);
impl VkExternalFenceFeatureFlags {
    pub const EXPORTABLE: Self = Self(0x1);
    pub const IMPORTABLE: Self = Self(0x2);
}
pub type VkExternalFenceFeatureFlagBits = VkExternalFenceFeatureFlags;
vk_bitmask!(VkFenceImportFlags: VkFlags);
impl VkFenceImportFlags {
    pub const TEMPORARY: Self = Self(0x1);
}
pub type VkFenceImportFlagBits = VkFenceImportFlags;
vk_bitmask!(VkDebugUtilsMessageSeverityFlagsEXT: VkFlags);
impl VkDebugUtilsMessageSeverityFlagsEXT {
    pub const VERBOSE: Self = Self(0x1);
    pub const INFO: Self = Self(0x10);
    pub const WARNING: Self = Self(0x100);
    pub const ERROR: Self = Self(0x1000);
}
pub type VkDebugUtilsMessageSeverityFlagBitsEXT = VkDebugUtilsMessageSeverityFlagsEXT;
vk_bitmask!(VkDebugUtilsMessageTypeFlagsEXT: VkFlags);
impl VkDebugUtilsMessageTypeFlagsEXT {
    pub const GENERAL: Self = Self(0x1);
    pub const VALIDATION: Self = Self(0x2);
    pub const PERFORMANCE: Self = Self(0x4);
}
pub type VkDebugUtilsMessageTypeFlagBitsEXT = VkDebugUtilsMessageTypeFlagsEXT;
vk_bitmask!(VkDebugUtilsMessengerCreateFlagsEXT: VkFlags);
vk_bitmask!(VkDebugUtilsMessengerCallbackDataFlagsEXT: VkFlags);
vk_bitmask!(VkDescriptorBindingFlags: VkFlags);
impl VkDescriptorBindingFlags {
    pub const UPDATE_AFTER_BIND: Self = Self(0x1);
    pub const UPDATE_UNUSED_WHILE_PENDING: Self = Self(0x2);
    pub const PARTIALLY_BOUND: Self = Self(0x4);
    pub const VARIABLE_DESCRIPTOR_COUNT: Self = Self(0x8);
}
pub type VkDescriptorBindingFlagBits = VkDescriptorBindingFlags;
vk_bitmask!(VkResolveModeFlags: VkFlags);
impl VkResolveModeFlags {
    pub const NONE: Self = Self(0x0);
    pub const SAMPLE_ZERO: Self = Self(0x1);
    pub const AVERAGE: Self = Self(0x2);
    pub const MIN: Self = Self(0x4);
    pub const MAX: Self = Self(0x8);
}
pub type VkResolveModeFlagBits = VkResolveModeFlags;
vk_bitmask!(VkToolPurposeFlags: VkFlags);
impl VkToolPurposeFlags {
    pub const VALIDATION: Self = Self(0x1);
    pub const PROFILING: Self = Self(0x2);
    pub const TRACING: Self = Self(0x4);
    pub const ADDITIONAL_FEATURES: Self = Self(0x8);
    pub const MODIFYING_FEATURES: Self = Self(0x10);
    pub const DEBUG_REPORTING_BIT_EXT: Self = Self(0x20);
    pub const DEBUG_MARKERS_BIT_EXT: Self = Self(0x40);
}
pub type VkToolPurposeFlagBits = VkToolPurposeFlags;
vk_bitmask!(VkSubmitFlags: VkFlags);
impl VkSubmitFlags {
    pub const PROTECTED: Self = Self(0x1);
}
pub type VkSubmitFlagBits = VkSubmitFlags;
vk_bitmask!(VkHostImageCopyFlags: VkFlags);
impl VkHostImageCopyFlags {
    pub const MEMCPY: Self = Self(0x1);
}
pub type VkHostImageCopyFlagBits = VkHostImageCopyFlags;
vk_bitmask!(VkPresentScalingFlagsKHR: VkFlags);
impl VkPresentScalingFlagsKHR {
    pub const ONE_TO_ONE: Self = Self(0x1);
    pub const ONE_TO_ONE_BIT_EXT: Self = Self::ONE_TO_ONE;
    pub const ASPECT_RATIO_STRETCH: Self = Self(0x2);
    pub const ASPECT_RATIO_STRETCH_BIT_EXT: Self = Self::ASPECT_RATIO_STRETCH;
    pub const STRETCH: Self = Self(0x4);
    pub const STRETCH_BIT_EXT: Self = Self::STRETCH;
}
pub type VkPresentScalingFlagBitsKHR = VkPresentScalingFlagsKHR;
vk_bitmask!(VkPresentGravityFlagsKHR: VkFlags);
impl VkPresentGravityFlagsKHR {
    pub const MIN: Self = Self(0x1);
    pub const MIN_BIT_EXT: Self = Self::MIN;
    pub const MAX: Self = Self(0x2);
    pub const MAX_BIT_EXT: Self = Self::MAX;
    pub const CENTERED: Self = Self(0x4);
    pub const CENTERED_BIT_EXT: Self = Self::CENTERED;
}
pub type VkPresentGravityFlagBitsKHR = VkPresentGravityFlagsKHR;
vk_bitmask!(VkPresentStageFlagsEXT: VkFlags);
impl VkPresentStageFlagsEXT {
    pub const QUEUE_OPERATIONS_END: Self = Self(0x1);
    pub const REQUEST_DEQUEUED: Self = Self(0x2);
    pub const IMAGE_FIRST_PIXEL_OUT: Self = Self(0x4);
    pub const IMAGE_FIRST_PIXEL_VISIBLE: Self = Self(0x8);
}
pub type VkPresentStageFlagBitsEXT = VkPresentStageFlagsEXT;
vk_bitmask!(VkPastPresentationTimingFlagsEXT: VkFlags);
impl VkPastPresentationTimingFlagsEXT {
    pub const ALLOW_PARTIAL_RESULTS: Self = Self(0x1);
    pub const ALLOW_OUT_OF_ORDER_RESULTS: Self = Self(0x2);
}
pub type VkPastPresentationTimingFlagBitsEXT = VkPastPresentationTimingFlagsEXT;
vk_bitmask!(VkPresentTimingInfoFlagsEXT: VkFlags);
impl VkPresentTimingInfoFlagsEXT {
    pub const PRESENT_AT_RELATIVE_TIME: Self = Self(0x1);
    pub const PRESENT_AT_NEAREST_REFRESH_CYCLE: Self = Self(0x2);
}
pub type VkPresentTimingInfoFlagBitsEXT = VkPresentTimingInfoFlagsEXT;
